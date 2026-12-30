//! Focus Area: selects the parts of a picture that are in focus, judged by
//! how much fine detail each neighbourhood holds. Flat but sharp areas (a
//! clear sky, a plain wall) carry no detail and are not picked up.

use super::image::Image;
use crate::filter::blur::{box_blur, gaussian};

fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A local sharpness map, 0 for blurred and about 1 for the sharpest areas.
pub fn sharpness(image: &Image, noise: f32) -> Vec<f32> {
    let (w, h) = (image.w, image.h);
    let mut luma = image.luma();
    gaussian(&mut luma, w, h, noise.clamp(0.0, 10.0) * 0.25);
    let at = |x: i64, y: i64| {
        luma[y.clamp(0, h as i64 - 1) as usize * w + x.clamp(0, w as i64 - 1) as usize]
    };
    let mut detail = vec![0.0f32; w * h];
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let lap = 4.0 * at(x, y) - at(x - 1, y) - at(x + 1, y) - at(x, y - 1) - at(x, y + 1);
            detail[y as usize * w + x as usize] = lap.abs();
        }
    }
    box_blur(&mut detail, w, h, (w.min(h) / 50).max(2));
    let mut sorted = detail.clone();
    sorted.sort_by(f32::total_cmp);
    let top = sorted
        .get(sorted.len() * 95 / 100)
        .copied()
        .unwrap_or(1.0)
        .max(1e-4);
    detail.iter().map(|d| d / top).collect()
}

/// Coverage 0..=255. `range` (0..=10) widens what counts as in focus;
/// `noise` (0..=10) ignores fine grain.
pub fn focus_area(image: &Image, range: f32, noise: f32) -> Vec<u8> {
    let (w, h) = (image.w, image.h);
    let threshold = 0.55 * (1.0 - range.clamp(0.0, 10.0) / 10.0).powf(1.5) + 0.04;
    let mut mask: Vec<f32> = sharpness(image, noise)
        .iter()
        .map(|&s| soft((s - threshold * 0.7) / (threshold * 0.6)))
        .collect();
    // Close small holes and round the edge.
    gaussian(&mut mask, w, h, (w.min(h) as f32 / 80.0).max(1.0));
    mask.iter()
        .map(|&v| (soft((v - 0.35) / 0.3) * 255.0 + 0.5) as u8)
        .collect()
}
