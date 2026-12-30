//! Whether something that a model calls an object can be seen at all.

use super::image::Image;
use super::rim::{both_sides, depths, mix};

/// The least difference that counts, of 1.
const STEP: f32 = 10.0 / 255.0;
/// One in this many pixels along the edge has to show it.
const SHARE: usize = 5;

/// Whether the edge of `mask` is an edge in the picture too: along a good part
/// of it the colors inside are not those outside.
pub fn stands_out(image: &Image, mask: &[f32]) -> bool {
    let size = (image.w, image.h);
    let on: Vec<bool> = mask.iter().map(|v| *v > 0.5).collect();
    let depth = depths(&on, size, 3);
    let weigh = |j: usize| {
        let sure = match depth[j] {
            1 => 0.004,
            2 => 0.06,
            _ => 1.0,
        };
        (on[j], sure)
    };
    let (mut seen, mut all) = (0, 0);
    for i in (0..on.len()).filter(|&i| on[i] && depth[i] == 1) {
        all += 1;
        if let Some((front, back)) = both_sides(|j| image.px[j], weigh, size, i, 4) {
            seen += usize::from(mix(&image.px[i], &front, &back).apart > STEP * STEP);
        }
    }
    seen * SHARE > all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thin_line_round_nothing_is_not_an_object() {
        let inside = |i: usize, by: usize| {
            let (x, y) = (i % 100, i / 100);
            (20 + by..80 - by).contains(&x) && (20 + by..70 - by).contains(&y)
        };
        let mask: Vec<f32> = (0..9000)
            .map(|i| f32::from(u8::from(inside(i, 0))))
            .collect();
        let line = |i: usize| inside(i, 0) && !inside(i, 1);
        let px = (0..9000).map(|i| [if line(i) { 0.8 } else { 1.0 }; 3]);
        assert!(!stands_out(&Image::new(100, 90, px.collect()), &mask));
        let px = (0..9000).map(|i| [if inside(i, 0) { 0.8 } else { 1.0 }; 3]);
        assert!(stands_out(&Image::new(100, 90, px.collect()), &mask));
    }
}
