//! Duotone: a gray picture printed with one to four inks.

use crate::depth::Px;

/// Points on an ink's curve, at gray levels 100%, 75%, 50%, 25% and 0%
/// (white to black). Each is how much of the ink is laid down, 0..1.
pub const CURVE_POINTS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub color: [u8; 3],
    pub curve: [f32; CURVE_POINTS],
}

impl Ink {
    /// Full ink in the shadows, none in the highlights, in a straight line.
    pub fn linear(color: [u8; 3]) -> Self {
        Self {
            color,
            curve: [0.0, 0.25, 0.5, 0.75, 1.0],
        }
    }

    /// How much ink goes down for a gray level (0 black .. 1 white).
    fn amount(&self, gray: f32) -> f32 {
        let at = (1.0 - gray.clamp(0.0, 1.0)) * (CURVE_POINTS - 1) as f32;
        let i = (at.floor() as usize).min(CURVE_POINTS - 2);
        let t = at - i as f32;
        (self.curve[i] + (self.curve[i + 1] - self.curve[i]) * t).clamp(0.0, 1.0)
    }
}

/// One to four inks.
#[derive(Clone, Debug, PartialEq)]
pub struct Duotone {
    pub inks: Vec<Ink>,
}

impl Default for Duotone {
    /// Black plus a warm brown, as a starting point.
    fn default() -> Self {
        let mut warm = Ink::linear([196, 128, 64]);
        warm.curve = [0.0, 0.3, 0.55, 0.8, 1.0];
        Self {
            inks: vec![Ink::linear([0, 0, 0]), warm],
        }
    }
}

impl Duotone {
    /// The colour printed for a gray level: paper white, darkened by each
    /// ink in proportion to how much of it lands there.
    pub fn colour_at(&self, gray: f32) -> [f32; 3] {
        let mut out = [1.0f32; 3];
        for ink in &self.inks {
            let a = ink.amount(gray);
            for (c, o) in out.iter_mut().enumerate() {
                *o *= 1.0 - a * (1.0 - f32::from(ink.color[c]) / 255.0);
            }
        }
        out
    }

    /// Colours gray pixels with the inks.
    pub fn apply(&self, block: &mut [Px]) {
        let ramp: Vec<[f32; 3]> = (0..=255)
            .map(|i| self.colour_at(i as f32 / 255.0))
            .collect();
        for p in block {
            let g = crate::color::luma(p[0], p[1], p[2]).clamp(0.0, 1.0) * 255.0;
            let (i, t) = (g.floor() as usize, g.fract());
            let (a, b) = (ramp[i], ramp[(i + 1).min(255)]);
            for c in 0..3 {
                p[c] = a[c] + (b[c] - a[c]) * t;
            }
        }
    }
}
