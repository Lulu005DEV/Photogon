//! Cut-outs on large images: the graph cut runs on a reduced copy and the
//! result is brought back to full size and gets the exact edge there.

use super::grabcut::{GrabCut, Hint, grabcut};
use super::image::Image;
use super::object_edge::exact_object;
use super::region::{RegionSettings, grow_region};
use super::salient::salience;
use super::subject::cut_by;

/// Longest side of the copy the graph cut works on.
pub const WORK_SIDE: usize = 224;

/// Bilinear enlargement of a mask made on a copy reduced by `factor`.
pub fn enlarge(mask: &[f32], sw: usize, sh: usize, factor: usize, w: usize, h: usize) -> Vec<f32> {
    let at = |x: i64, y: i64| {
        let (x, y) = (
            x.clamp(0, sw as i64 - 1) as usize,
            y.clamp(0, sh as i64 - 1) as usize,
        );
        mask[y * sw + x]
    };
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let fy = (y as f32 + 0.5) / factor as f32 - 0.5;
        let (y0, ty) = (fy.floor(), fy - fy.floor());
        for x in 0..w {
            let fx = (x as f32 + 0.5) / factor as f32 - 0.5;
            let (x0, tx) = (fx.floor(), fx - fx.floor());
            let (x0, y0) = (x0 as i64, y0 as i64);
            let top = at(x0, y0) * (1.0 - tx) + at(x0 + 1, y0) * tx;
            let bottom = at(x0, y0 + 1) * (1.0 - tx) + at(x0 + 1, y0 + 1) * tx;
            out.push(top * (1.0 - ty) + bottom * ty);
        }
    }
    out
}

/// Turns a cut made on the reduced copy into a full-size mask.
pub fn finish(full: &Image, small: &[bool], sw: usize, sh: usize, factor: usize) -> Vec<f32> {
    let hard: Vec<f32> = small.iter().map(|&v| if v { 1.0 } else { 0.0 }).collect();
    let big = enlarge(&hard, sw, sh, factor, full.w, full.h);
    exact_object(full, &big, factor as f32)
}

/// Object Selection: the object inside the box `(x, y, w, h)`, as a soft mask
/// the size of the image. `None` if the box is empty.
pub fn cut_out_box(image: &Image, rect: (usize, usize, usize, usize)) -> Option<Vec<f32>> {
    let (x, y, w, h) = rect;
    if w < 4 || h < 4 || x + w > image.w || y + h > image.h {
        return None;
    }
    // Only the box and some of what is around it, for more detail.
    let (mx, my) = ((w / 3).max(8), (h / 3).max(8));
    let (x0, y0) = (x.saturating_sub(mx), y.saturating_sub(my));
    let (x1, y1) = ((x + w + mx).min(image.w), (y + h + my).min(image.h));
    let (pw, ph) = (x1 - x0, y1 - y0);
    let px = (y0..y1)
        .flat_map(|y| image.px[y * image.w + x0..y * image.w + x1].iter().copied())
        .collect();
    let part = Image::new(pw, ph, px);
    let (small, factor) = part.reduced(WORK_SIDE);
    let (sw, sh) = (small.w, small.h);
    let outside: Vec<bool> = (0..sw * sh)
        .map(|i| {
            let (cx, cy) = (i % sw * factor + x0, i / sw * factor + y0);
            cx < x || cy < y || cx + factor > x + w || cy + factor > y + h
        })
        .collect();
    let cut = in_box(&small, &outside);
    let soft = finish(&part, &cut, sw, sh, factor);
    let mut out = vec![0.0; image.w * image.h];
    for (row, line) in soft.chunks_exact(pw).enumerate() {
        let at = (y0 + row) * image.w + x0;
        out[at..at + pw].copy_from_slice(line);
    }
    Some(out)
}

/// The object in the part of a picture that is not `outside`.
fn in_box(image: &Image, outside: &[bool]) -> Vec<bool> {
    let (w, h) = (image.w, image.h);
    let inside: Vec<usize> = (0..w * h).filter(|&i| !outside[i]).collect();
    let ends = |v: &dyn Fn(usize) -> usize| {
        let low = inside.iter().map(|&i| v(i)).min().unwrap_or(0) as f32;
        let high = inside.iter().map(|&i| v(i)).max().unwrap_or(0) as f32;
        ((low + high) / 2.0, ((high - low) / 2.0).max(1.0))
    };
    let ((cx, rx), (cy, ry)) = (ends(&|i| i % w), ends(&|i| i / w));
    // What is above, below, left and right of the box.
    let side = |keep: &dyn Fn(f32, f32) -> bool| -> Vec<usize> {
        (0..w * h)
            .filter(|&i| outside[i] && keep((i % w) as f32, (i / w) as f32))
            .collect()
    };
    let parts = [
        side(&|_, y| y < cy - ry),
        side(&|_, y| y > cy + ry),
        side(&|x, _| x < cx - rx),
        side(&|x, _| x > cx + rx),
    ];
    if parts.iter().all(Vec::is_empty) {
        // The box is the whole picture.
        let hints = vec![Hint::Maybe; w * h];
        return grabcut(image, &hints, GrabCut::default());
    }
    match salience(image, &parts, (cx, cy), (rx * 0.9, ry * 0.9)) {
        Some(map) => cut_by(image, &map, Some(outside)),
        None => outside.iter().map(|o| !o).collect(),
    }
}

/// Longest side of the copy that Quick Selection works on.
const QUICK_SIDE: usize = 1200;

/// `grow_region` for big images: it runs on a reduced copy and the mask is
/// enlarged again. `stroke` and the radius are in full-size pixels.
pub fn grow_region_scaled(
    image: &Image,
    stroke: &[(f32, f32)],
    settings: RegionSettings,
) -> Vec<u8> {
    let (small, factor) = image.reduced(QUICK_SIDE);
    let scale = factor as f32;
    let reduced: Vec<(f32, f32)> = stroke
        .iter()
        .map(|&(x, y)| (x / scale, y / scale))
        .collect();
    let mask = grow_region(
        &small,
        &reduced,
        RegionSettings {
            radius: (settings.radius / scale).max(1.0),
            ..settings
        },
    );
    if factor == 1 {
        return mask;
    }
    let soft: Vec<f32> = mask.iter().map(|&v| f32::from(v) / 255.0).collect();
    let mut large = enlarge(&soft, small.w, small.h, factor, image.w, image.h);
    if !settings.brush_only {
        large = exact_object(image, &large, scale);
    }
    large
        .iter()
        .map(|&v| (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8)
        .collect()
}
