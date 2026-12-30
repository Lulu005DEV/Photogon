//! Pictures to look at: Photoshop's, Photogon's and where they differ, side
//! by side.

use std::path::Path;

use image::{Rgb, RgbImage};

use crate::check::Checked;

/// The space between the pictures.
const GAP: u32 = 8;
/// Differences and their colors; between two of them the colors blend.
const SCALE: [(f32, [f32; 3]); 5] = [
    (0.0, [255.0, 255.0, 255.0]),
    (2.0, [255.0, 226.0, 110.0]),
    (8.0, [240.0, 90.0, 40.0]),
    (25.0, [140.0, 0.0, 60.0]),
    (60.0, [20.0, 0.0, 30.0]),
];

fn heat(d: f32) -> Rgb<u8> {
    let last = SCALE[SCALE.len() - 1].1;
    let step = SCALE.windows(2).find(|w| d < w[1].0);
    let color = step.map_or(last, |w| {
        let part = (d - w[0].0) / (w[1].0 - w[0].0);
        [0, 1, 2].map(|c| w[0].1[c] + (w[1].1[c] - w[0].1[c]) * part)
    });
    Rgb(color.map(|v| v.round() as u8))
}

fn byte(p: [f32; 4]) -> Rgb<u8> {
    Rgb([p[0], p[1], p[2]].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
}

/// Left to right: Photoshop, Photogon as the file opens, and the difference;
/// where something was drawn again, that and its difference follow.
pub fn save(checked: &Checked, path: &Path) -> Result<(), String> {
    let (w, h) = checked.size;
    let pictures = &checked.pictures;
    let colors = |px: &[[f32; 4]]| px.iter().map(|&p| byte(p)).collect::<Vec<_>>();
    let heats = |map: &[f32]| map.iter().map(|&d| heat(d)).collect::<Vec<_>>();
    let mut all = vec![
        colors(&pictures.theirs),
        colors(&pictures.opens),
        heats(&checked.opens.map),
    ];
    if let (Some(px), Some(Ok(m))) = (&pictures.redrawn, &checked.redrawn) {
        all.extend([colors(px), heats(&m.map)]);
    }
    let count = all.len() as u32;
    let size = (w * count + GAP * (count - 1), h);
    let mut out = RgbImage::from_pixel(size.0, size.1, Rgb([90, 90, 90]));
    for (i, picture) in (0..count).zip(&all) {
        for (at, color) in (0..w * h).zip(picture) {
            out.put_pixel(i * (w + GAP) + at % w, at / w, *color);
        }
    }
    out.save(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_difference_is_white_and_a_great_one_is_dark() {
        assert_eq!(heat(0.0), Rgb([255, 255, 255]));
        assert_eq!(heat(2.0), Rgb([255, 226, 110]));
        assert_eq!(heat(500.0), Rgb([20, 0, 30]));
    }
}
