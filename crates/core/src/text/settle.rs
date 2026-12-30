//! Letters begin at whole pixels, as Photoshop has them, which keeps the same
//! letter looking the same all along a line.

use super::layout::Layout;
use crate::doc::TextSpec;

/// The part of a pixel from which a letter goes on to the next one. Measured
/// on 98 letters set by Photoshop 2026: up to 0.73 stayed, from 0.76 moved.
const ON: f64 = 0.75;

fn settled(at: f32, scale: f64, shift: f64) -> f32 {
    let there = f64::from(at) * scale + shift;
    (((there + 1.0 - ON).floor() - shift) / scale) as f32
}

/// Moves the letters of upright text to the pixels they are drawn from.
/// Turned, bent and curved text stays where it is.
pub fn on_pixels(layout: &mut Layout, spec: &TextSpec) {
    let [a, b, c, d, e, f] = spec.transform;
    let upright = b == 0.0 && c == 0.0 && a != 0.0 && d != 0.0;
    if !upright || spec.warp.is_some() || spec.on_path.is_some() {
        return;
    }
    for glyph in &mut layout.glyphs {
        glyph.x = settled(glyph.x, a, e);
        glyph.y = settled(glyph.y, d, f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_quarters_of_a_pixel_is_the_next_one() {
        assert_eq!(settled(4.7, 1.0, 8.0), 4.0);
        assert_eq!(settled(4.8, 1.0, 8.0), 5.0);
        // At twice the size, 4.8 is 9.6 pixels on.
        assert_eq!(settled(4.8, 2.0, 0.0), 4.5);
    }
}
