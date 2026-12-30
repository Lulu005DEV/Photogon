//! Blending CMYK pixels: on the inks themselves, as the PDF specification
//! describes it (ISO 32000, 11.3.5) and Photoshop's manual says. Values are
//! light, so Multiply adds ink as it darkens elsewhere.

use crate::blend::{BlendMode, mix};
use crate::color::luma;

/// Cyan, magenta, yellow and black, as light.
pub type Inks = [f32; 4];

/// How bright four inks look, roughly: what the three colors leave, dimmed
/// by the black.
pub fn gray(c: Inks) -> f32 {
    luma(c[0], c[1], c[2]) * c[3]
}

pub fn blend(mode: BlendMode, b: Inks, s: Inks) -> Inks {
    let three = |c: Inks| [c[0], c[1], c[2]];
    let with = |c: [f32; 3], k: f32| [c[0], c[1], c[2], k];
    match mode {
        // The modes that know hues change cyan, magenta and yellow and keep
        // the black of one of the two.
        BlendMode::Hue | BlendMode::Saturation | BlendMode::Color => {
            with(mix(mode, three(b), three(s)), b[3])
        }
        BlendMode::Luminosity => with(mix(mode, three(b), three(s)), s[3]),
        BlendMode::DarkerColor if gray(s) < gray(b) => s,
        BlendMode::LighterColor if gray(s) > gray(b) => s,
        BlendMode::DarkerColor | BlendMode::LighterColor => b,
        other => with(
            mix(other, three(b), three(s)),
            mix(other, [b[3]; 3], [s[3]; 3])[0],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiply_adds_ink_and_black_is_an_ink_too() {
        let (b, s) = ([0.5, 1.0, 1.0, 0.8], [0.5, 0.5, 1.0, 0.5]);
        let out = blend(BlendMode::Multiply, b, s);
        let want = [0.25, 0.5, 1.0, 0.4];
        assert!(out.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6));
    }

    #[test]
    fn color_keeps_the_black_below_and_luminosity_the_black_above() {
        let (b, s) = ([0.2, 0.6, 0.9, 0.7], [0.9, 0.1, 0.4, 0.3]);
        assert_eq!(blend(BlendMode::Color, b, s)[3], 0.7);
        assert_eq!(blend(BlendMode::Hue, b, s)[3], 0.7);
        assert_eq!(blend(BlendMode::Luminosity, b, s)[3], 0.3);
        assert_eq!(blend(BlendMode::DarkerColor, b, s), s);
    }
}
