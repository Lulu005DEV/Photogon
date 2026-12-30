//! What the numbers of a picture look like, as numbers a difference can be
//! taken of.

use photogon_core::Document;
use photogon_core::mode::ColorMode;
use photogon_core::tile::InkPx;

use crate::delta::{Lab, difference};

/// Lab's neutral a and b, as an 8-bit file stores them.
const NEUTRAL: f32 = 128.0 / 255.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Red, green and blue, or a gray for all three; taken for sRGB.
    Rgb,
    /// The same as amounts of light: 32-bit pictures.
    Light,
    Lab,
    /// Four inks, 1 being none.
    Inks,
}

impl Kind {
    pub fn of(doc: &Document) -> Self {
        match doc.info.mode {
            ColorMode::Cmyk => Self::Inks,
            ColorMode::Lab => Self::Lab,
            _ if doc.info.linear => Self::Light,
            _ => Self::Rgb,
        }
    }

    /// The pixel laid over white, and solid.
    pub fn over_white(self, p: InkPx) -> InkPx {
        let white = match self {
            Self::Lab => [1.0, NEUTRAL, NEUTRAL, 1.0, 1.0],
            _ => [1.0; 5],
        };
        let mix = |i: usize| p[i] * p[3] + white[i] * (1.0 - p[3]);
        [mix(0), mix(1), mix(2), 1.0, mix(4)]
    }

    /// How far apart two solid pixels are: CIEDE2000, or for inks the most
    /// that one of them differs, in percent of full ink.
    pub fn apart(self, a: InkPx, b: InkPx) -> f64 {
        if a == b {
            0.0
        } else if self == Self::Inks {
            let each = [0, 1, 2, 4].map(|i| f64::from((a[i] - b[i]).abs()) * 100.0);
            each.into_iter().fold(0.0, f64::max)
        } else {
            difference(self.lab(a), self.lab(b))
        }
    }

    fn lab(self, p: InkPx) -> Lab {
        let c = [p[0], p[1], p[2]].map(f64::from);
        match self {
            Self::Lab => [c[0] * 100.0, c[1] * 255.0 - 128.0, c[2] * 255.0 - 128.0],
            Self::Light => from_light(c),
            Self::Rgb | Self::Inks => from_light(c.map(light)),
        }
    }
}

/// sRGB's curve.
fn light(v: f64) -> f64 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Light with sRGB's primaries as Lab for its own white (D65).
fn from_light([r, g, b]: [f64; 3]) -> Lab {
    let x = (0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b) / 0.950_47;
    let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175 * b;
    let z = (0.019_333_9 * r + 0.119_192 * g + 0.950_304_1 * b) / 1.088_83;
    let f = |t: f64| {
        if t > 216.0 / 24_389.0 {
            t.cbrt()
        } else {
            (24_389.0 / 27.0 * t + 16.0) / 116.0
        }
    };
    let (x, y, z) = (f(x), f(y), f(z));
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_red_has_its_known_lab_numbers() {
        let [l, a, b] = Kind::Rgb.lab([1.0, 0.0, 0.0, 1.0, 1.0]);
        assert!((l - 53.24).abs() < 0.01 && (a - 80.09).abs() < 0.01 && (b - 67.2).abs() < 0.01);
    }

    #[test]
    fn one_step_of_a_gray_is_less_than_shows() {
        let at = |v: f32| [v / 255.0, v / 255.0, v / 255.0, 1.0, 1.0];
        let step = Kind::Rgb.apart(at(128.0), at(129.0));
        assert!(step > 0.1 && step < 0.6, "{step}");
    }

    #[test]
    fn ten_percent_of_an_ink_is_ten() {
        let (a, b) = ([1.0; 5], [1.0, 1.0, 1.0, 1.0, 0.9]);
        assert!((Kind::Inks.apart(a, b) - 10.0).abs() < 1e-4);
    }

    #[test]
    fn a_clear_pixel_over_white_is_white() {
        let p = Kind::Lab.over_white([0.2, 0.9, 0.1, 0.0, 1.0]);
        assert_eq!(p, [1.0, NEUTRAL, NEUTRAL, 1.0, 1.0]);
    }
}
