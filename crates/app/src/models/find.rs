//! Finding the subject, the sky or an object in a document.

use photogon_ai::click::{Click, Seen};
use photogon_ai::picture::Area;
use photogon_ai::{Kit, Map, Model, Picture, Result, sky};
use photogon_core::segment::{Image, fit_sky, guided_filter, take_soft_edge};

use super::edge;

/// What to tell when a model failed and the old way was taken.
pub fn instead(problem: &str) -> String {
    format!("Done without the model, because {problem}.")
}

pub fn picture(image: &Image) -> Picture {
    Picture {
        w: image.w,
        h: image.h,
        rgb: image.px.clone(),
    }
}

/// A map made on a grid of `cells` places a side is blurred when it is made
/// as large as the picture. Here it is laid along the edges of the picture
/// again.
fn along_edges(image: &Image, map: Map, cells: usize) -> Vec<f32> {
    let cell = image.w.max(image.h) as f32 / cells as f32;
    if cell <= 1.0 {
        return map.data;
    }
    let radius = (cell * 1.5).ceil() as usize;
    guided_filter(image, &map.data, radius.clamp(2, 40), 1e-4)
}

/// Nothing stands out if no place is more than half. What is nearly all or
/// nearly nothing becomes just that, or a trace of it would stay behind when
/// the selection is moved.
fn some(mut map: Vec<f32>) -> Option<Vec<f32>> {
    map.iter_mut()
        .for_each(|v| *v = ((*v - 0.04) / 0.92).clamp(0.0, 1.0));
    map.iter().any(|v| *v > 0.5).then_some(map)
}

pub fn subject(kit: &Kit, image: &Image) -> Result<Option<Vec<f32>>> {
    let map = kit.subject()?.find(&picture(image))?;
    Ok(some(along_edges(image, map, 1024)))
}

pub fn sky(kit: &Kit, image: &Image) -> Result<Option<Vec<f32>>> {
    let model = kit.click()?;
    let picture = picture(image);
    let seen = model.look(&picture)?;
    let map = sky::find(&model, &seen, &picture)?;
    Ok(map.and_then(|m| some(fit_sky(image, &m.data))))
}

/// The part of the picture to look at for an object in `r` (left, top, right
/// and bottom): the object and as much again around it.
fn around(r: [f32; 4], (w, h): (usize, usize)) -> Area {
    let more = (r[2] - r[0]).max(r[3] - r[1]) * 0.5 + 16.0;
    let low = |v: f32| (v - more).max(0.0) as usize;
    let high = |v: f32, all: usize| ((v + more).max(1.0) as usize).min(all);
    let (x, y) = (low(r[0]).min(w - 1), low(r[1]).min(h - 1));
    Area {
        x,
        y,
        w: high(r[2], w).max(x + 1) - x,
        h: high(r[3], h).max(y + 1) - y,
    }
}

/// A box round so much of the picture is one round all of it.
const MOST: f32 = 0.7;

fn share([l, t, r, b]: [f32; 4], image: &Image) -> f32 {
    (r - l).max(0.0) * (b - t).max(0.0) / (image.w * image.h).max(1) as f32
}

/// The subject of a part of a picture, as far as it is in the box.
fn subject_in(kit: &Kit, part: &Picture, r: [f32; 4]) -> Result<Option<Vec<f32>>> {
    let map = kit.subject()?.find(part)?;
    let guide = Image::new(part.w, part.h, part.rgb.clone());
    let mut map = along_edges(&guide, map, 1024);
    for (i, v) in map.iter_mut().enumerate() {
        let (x, y) = ((i % part.w) as f32 + 0.5, (i / part.w) as f32 + 0.5);
        if x < r[0] || x > r[2] || y < r[1] || y > r[3] {
            *v = 0.0;
        }
    }
    Ok(some(map))
}

/// The object in a box, cut out of a closer look at that part of the
/// picture, so small things in large photos get clean edges too. Nothing is
/// chosen if there is nothing to be seen there. A box round nearly the whole
/// picture says little about what is meant; there the subject model knows
/// better, if it is there.
pub fn in_box(kit: &Kit, image: &Image, r: [f32; 4], on: Option<(f32, f32)>) -> Result<Vec<f32>> {
    let model = kit.click()?;
    let whole = picture(image);
    let area = around(r, (whole.w, whole.h));
    let part = whole.part(area);
    drop(whole);
    let seen = model.look(&part)?;
    let (x, y) = (area.x as f32, area.y as f32);
    let near = [r[0] - x, r[1] - y, r[2] - x, r[3] - y];
    let found = model.in_box(&seen, near, on.map(|(u, v)| (u - x, v - y)))?;
    let vague = found.before || (on.is_none() && share(r, image) > MOST);
    let subject = match vague && kit.store.has(Model::Subject) {
        true => subject_in(kit, &part, near)?,
        false => None,
    };
    let close = match subject {
        Some(map) => map,
        None => {
            let map = found.map.resized(area.w, area.h);
            edge::exact(&Image::new(area.w, area.h, part.rgb), &map)
        }
    };
    let mut out = vec![0.0; image.w * image.h];
    for (row, from) in close.chunks(area.w).enumerate() {
        let start = (area.y + row) * image.w + area.x;
        out[start..start + area.w].copy_from_slice(from);
    }
    Ok(out)
}

/// A selection with the soft edge of hair and fur, as the subject model sees
/// it in a closer look. `None` when the selection is not a subject.
pub fn hair(kit: &Kit, image: &Image, mask: &[u8]) -> Result<Option<Vec<u8>>> {
    let (w, h) = (image.w, image.h);
    let on = Map {
        w,
        h,
        data: mask.iter().map(|v| f32::from(*v) / 255.0).collect(),
    };
    let Some(b) = on.area() else {
        return Ok(None);
    };
    let more = b.w.max(b.h) / 6 + 16;
    let (x, y) = (b.x.saturating_sub(more), b.y.saturating_sub(more));
    let area = Area {
        x,
        y,
        w: (b.x + b.w + more).min(w) - x,
        h: (b.y + b.h + more).min(h) - y,
    };
    let part = picture(image).part(area);
    let soft = kit.subject()?.find(&part)?;
    let guide = Image::new(area.w, area.h, part.rgb);
    let soft = along_edges(&guide, soft, 1024);
    let own: Vec<u8> = on
        .part(area)
        .data
        .iter()
        .map(|v| (v * 255.0).round() as u8)
        .collect();
    let reach = (b.w.max(b.h) as f32 * 0.08).max(8.0);
    let Some(edge) = take_soft_edge(&own, &soft, (area.w, area.h), reach) else {
        return Ok(None);
    };
    let mut out = mask.to_vec();
    for (row, from) in edge.chunks(area.w).enumerate() {
        let start = (area.y + row) * w + area.x;
        out[start..start + area.w].copy_from_slice(from);
    }
    Ok(Some(out))
}

/// The object at a point, roughly, from what was seen of the whole picture: a
/// part of it first, and then more, for as long as `say` wants.
pub fn at_point(
    model: &Click,
    seen: &Seen,
    at: (f32, f32),
    mut say: impl FnMut(Map) -> bool,
) -> Result<()> {
    model.whole(seen, at, |m| say(m.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closer_look_stays_on_the_picture() {
        let a = around([90.0, 5.0, 130.0, 25.0], (140, 80));
        assert_eq!((a.x, a.y, a.x + a.w, a.y + a.h), (54, 0, 140, 61));
        let a = around([500.0, 500.0, 600.0, 600.0], (140, 80));
        assert!(a.w >= 1 && a.h >= 1 && a.x + a.w <= 140 && a.y + a.h <= 80);
    }

    #[test]
    fn a_blurred_map_is_laid_along_the_edge() {
        // Dark left of 100, light right of it; the map is off by a few.
        let (w, h) = (256 * 8, 32);
        let light = |i: usize| if i % w < 100 { [0.1; 3] } else { [0.9; 3] };
        let image = Image::new(w, h, (0..w * h).map(light).collect());
        let soft = |i: usize| ((i % w) as f32 - 92.0).clamp(0.0, 12.0) / 12.0;
        let map = Map {
            w,
            h,
            data: (0..w * h).map(soft).collect(),
        };
        let out = along_edges(&image, map, 256);
        let row = &out[16 * w..17 * w];
        assert!(row[97] < 0.35 && row[102] > 0.65, "{:?}", &row[94..106]);
    }
}
