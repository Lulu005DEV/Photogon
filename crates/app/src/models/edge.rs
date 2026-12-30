//! The model says roughly where an object is, on a grid of its own. Here its
//! answer gets the edge that the object has in the picture, and answers that
//! show nothing the eye can see are left out.

use photogon_ai::Map;
use photogon_core::segment::{Image, exact_object, stands_out, without_crumbs};

/// The longest side of the copy of a picture that objects are shown on.
pub const SIDE: usize = 1200;
/// The places a side of the model's own grid.
const GRID: usize = 256;

/// The exact object in all of `image`, or nothing if there is none to be seen.
pub fn exact(image: &Image, map: &Map) -> Vec<f32> {
    let cell = image.w.max(image.h) as f32 / GRID as f32;
    let mask = exact_object(image, &map.data, cell);
    let all = mask.iter().all(|v| *v > 0.5);
    match all || stands_out(image, &mask) {
        true => mask,
        false => vec![0.0; mask.len()],
    }
}

/// What lies along most of the picture's border is what is behind things.
fn is_ground(map: &Map) -> bool {
    let (w, h) = (map.w, map.h);
    let rim = (0..w)
        .flat_map(|x| [x, (h - 1) * w + x])
        .chain((0..h).flat_map(|y| [y * w, y * w + w - 1]));
    let on = rim.filter(|&i| map.data[i] > 0.5).count();
    on * 10 > (w + h) * 2 * 6
}

/// The object at a point (from 0 to 1 across and down) as it is shown.
pub fn shown(image: &Image, map: &Map, at: (f32, f32)) -> Option<Map> {
    let (w, h) = (image.w, image.h);
    let large = map.resized(w, h);
    let cell = w.max(h) as f32 / map.w.max(map.h) as f32;
    let mut data = exact_object(image, &large.data, cell);
    let place = |v: f32, all: usize| ((v * all as f32).max(0.0) as usize).min(all - 1);
    without_crumbs(&mut data, (w, h));
    let on = data[place(at.1, h) * w + place(at.0, w)] > 0.5;
    let seen = on && stands_out(image, &data);
    Some(Map { w, h, data }).filter(|m| seen && !is_ground(m))
}

/// The object that was shown, in the whole picture.
pub fn enlarged(image: &Image, shown: &Map) -> Vec<f32> {
    let cell = image.w as f32 / shown.w as f32;
    if cell <= 1.0 {
        return shown.resized(image.w, image.h).data;
    }
    let large = shown.resized(image.w, image.h);
    exact_object(image, &large.data, cell)
}

/// Whether a mask of the whole picture is about what was shown.
pub fn agree(mask: &[f32], w: usize, shown: &Map) -> bool {
    let h = mask.len() / w.max(1);
    let (mut both, mut either) = (0usize, 0usize);
    for (i, v) in shown.data.iter().enumerate() {
        let (x, y) = (i % shown.w * w / shown.w, i / shown.w * h / shown.h);
        let (a, b) = (*v > 0.5, mask[y * w + x] > 0.5);
        both += usize::from(a && b);
        either += usize::from(a || b);
    }
    both * 3 > either * 2
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Something darker by `by` in the middle of white, and its rough map.
    fn picture(by: f32) -> (Image, Map) {
        let on = |i: usize| (100..200).contains(&(i % 400)) && (100..180).contains(&(i / 400));
        let px = (0..400 * 300)
            .map(|i| [1.0 - if on(i) { by } else { 0.0 }; 3])
            .collect();
        let near = |i: usize| {
            let (x, y) = (i % 256 * 400 / 256, i / 256 * 300 / 256);
            (98..202).contains(&x) && (98..182).contains(&y)
        };
        let data = (0..256 * 256).map(|i| f32::from(u8::from(near(i))));
        let map = Map {
            w: 256,
            h: 256,
            data: data.collect(),
        };
        (Image::new(400, 300, px), map)
    }

    #[test]
    fn what_is_shown_has_the_edge_of_the_picture() {
        let (image, map) = picture(0.7);
        let found = shown(&image, &map, (0.375, 0.45)).map(|m| m.area());
        let a = found.flatten().unwrap_or_else(|| panic!("nothing"));
        assert_eq!((a.x, a.y, a.w, a.h), (100, 100, 100, 80));
    }

    #[test]
    fn what_cannot_be_seen_is_not_shown() {
        let (image, map) = picture(0.01);
        assert!(shown(&image, &map, (0.375, 0.45)).is_none());
        let large = map.resized(400, 300);
        assert!(exact(&image, &large).iter().all(|v| *v == 0.0));
    }

    #[test]
    fn the_ground_is_not_an_object() {
        let (image, mut map) = picture(0.7);
        map.data.iter_mut().for_each(|v| *v = 1.0 - *v);
        assert!(shown(&image, &map, (0.1, 0.1)).is_none());
    }

    #[test]
    fn two_answers_are_compared() {
        let (_, map) = picture(0.7);
        let same = map.resized(800, 600);
        assert!(agree(&same.data, 800, &map));
        let other: Vec<f32> = same.data.iter().rev().copied().collect();
        assert!(!agree(&other, 800, &map));
    }
}
