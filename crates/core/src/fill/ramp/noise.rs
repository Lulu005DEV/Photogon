//! Noise gradients: bands of random colors within limits. Photoshop's own
//! way of rolling them is not public, so the same number gives other bands
//! here than there; limits, model and roughness mean the same.

use serde::{Deserialize, Serialize};

use crate::color::{from_f32, rgb_to_hsl, to_f32};
use crate::color_spaces::{hsb_to_rgb, lab_to_rgb};
use crate::depth::Px;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoiseModel {
    #[default]
    Rgb,
    Hsb,
    Lab,
}

impl NoiseModel {
    pub const ALL: [(Self, &'static str); 3] =
        [(Self::Rgb, "RGB"), (Self::Hsb, "HSB"), (Self::Lab, "Lab")];

    /// The names of its three parts.
    pub fn parts(self) -> [&'static str; 3] {
        match self {
            Self::Rgb => ["Red", "Green", "Blue"],
            Self::Hsb => ["Hue", "Saturation", "Brightness"],
            Self::Lab => ["Lightness", "a", "b"],
        }
    }
}

/// A gradient that is rolled, not drawn.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Noise {
    pub seed: u32,
    /// How abruptly it changes, 0 to 100.
    pub roughness: f32,
    pub model: NoiseModel,
    /// The least and the most of each part and of the opacity, 0 to 1.
    pub min: [f32; 4],
    pub max: [f32; 4],
    /// Keeps the colors from being more vivid than print can show.
    pub restrict: bool,
    /// Rolls the opacity as well.
    pub transparency: bool,
}

impl Default for Noise {
    fn default() -> Self {
        Self {
            seed: 1,
            roughness: 50.0,
            model: NoiseModel::Rgb,
            min: [0.0; 4],
            max: [1.0; 4],
            restrict: false,
            transparency: false,
        }
    }
}

/// How far apart the strongest and the weakest part of a restricted color
/// may be.
const VIVID: f32 = 0.7;

/// A number from 0 to 1 that belongs to a place on one of the lines.
fn dice(seed: u32, line: u32, i: u32) -> f32 {
    let mut h = seed ^ line.wrapping_mul(0x9E37_79B9) ^ i.wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / 16_777_216.0
}

impl Noise {
    /// A wavy line through dice, with finer ones on top the rougher it is.
    fn line(&self, line: u32, t: f32) -> f32 {
        let rough = (self.roughness / 100.0).clamp(0.0, 1.0);
        let (mut sum, mut whole, mut much) = (0.0, 0.0, 1.0_f32);
        for k in 0..6 {
            let many = 4 << k;
            let at = t.clamp(0.0, 1.0) * many as f32;
            let i = (at as u32).min(many - 1);
            let u = at - i as f32;
            // Rough ones jump, smooth ones glide.
            let bend = u * u * (3.0 - 2.0 * u);
            let hard = ((bend - 0.5) * (1.0 + 7.0 * rough * rough) + 0.5).clamp(0.0, 1.0);
            let own = line * 8 + k;
            let (a, b) = (dice(self.seed, own, i), dice(self.seed, own, i + 1));
            sum += (a + (b - a) * hard) * much;
            whole += much;
            much *= rough;
        }
        // The middle is where most of it falls, so it is spread out.
        ((sum / whole - 0.5) * 1.5 + 0.5).clamp(0.0, 1.0)
    }

    pub fn at(&self, t: f32) -> Px {
        let part = |k: usize| {
            let (a, b) = (self.min[k].min(self.max[k]), self.min[k].max(self.max[k]));
            a + (b - a) * self.line(k as u32, t)
        };
        let v = [part(0), part(1), part(2)];
        let mut c = match self.model {
            NoiseModel::Rgb => [v[0], v[1], v[2], 1.0],
            NoiseModel::Hsb => to_f32(hsb_to_rgb([v[0] * 360.0, v[1] * 100.0, v[2] * 100.0])),
            NoiseModel::Lab => {
                let own = |v: f32| v * 255.0 - 128.0;
                to_f32(lab_to_rgb([v[0] * 100.0, own(v[1]), own(v[2])]).0)
            }
        };
        if self.restrict {
            let (_, _, l) = rgb_to_hsl(c[0], c[1], c[2]);
            let top = c[0].max(c[1]).max(c[2]);
            let spread = top - c[0].min(c[1]).min(c[2]);
            if spread > VIVID {
                for v in &mut c[..3] {
                    *v = l + (*v - l) * VIVID / spread;
                }
            }
        }
        if self.transparency {
            c[3] = part(3);
        }
        c
    }

    /// Colors like it, for programs that only know stops.
    pub fn stops(&self) -> Vec<super::Stop> {
        const N: usize = 32;
        (0..=N)
            .map(|i| i as f32 / N as f32)
            .map(|t| super::Stop::new(t, from_f32(self.at(t))))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jumps(n: &Noise) -> f32 {
        let at = |i: i32| n.at(i as f32 / 200.0)[0];
        (0..200).map(|i| (at(i + 1) - at(i)).abs()).sum()
    }

    #[test]
    fn it_is_repeatable_rougher_when_asked_and_another_with_another_number() {
        let mut n = Noise {
            roughness: 0.0,
            ..Noise::default()
        };
        assert_eq!(n.at(0.3), n.at(0.3));
        let smooth = jumps(&n);
        n.roughness = 100.0;
        assert!(jumps(&n) > smooth * 2.0, "{} {smooth}", jumps(&n));
        let was = n.at(0.3);
        n.seed = 2;
        assert_ne!(was, n.at(0.3));
    }

    #[test]
    fn limits_are_kept_in_every_model() {
        let mut n = Noise {
            min: [0.2, 0.0, 0.5, 0.25],
            max: [0.4, 0.0, 0.5, 0.75],
            transparency: true,
            ..Noise::default()
        };
        for i in 0..50 {
            let c = n.at(i as f32 / 49.0);
            assert!((0.2..=0.4).contains(&c[0]) && c[1] == 0.0 && c[2] == 0.5);
            assert!((0.25..=0.75).contains(&c[3]));
        }
        // No saturation is gray, in HSB; the middle of a and b is gray in Lab.
        n.model = NoiseModel::Hsb;
        let c = n.at(0.7);
        assert!((c[0] - c[1]).abs() < 0.01 && (c[1] - c[2]).abs() < 0.01);
        n.model = NoiseModel::Lab;
        (n.min, n.max) = ([0.0, 0.5, 0.5, 0.0], [1.0, 0.5, 0.5, 1.0]);
        let c = n.at(0.7);
        assert!((c[0] - c[1]).abs() < 0.02 && (c[1] - c[2]).abs() < 0.02);
    }

    #[test]
    fn restricted_colors_are_less_vivid() {
        let vivid = |restrict: bool| {
            let n = Noise {
                restrict,
                roughness: 100.0,
                ..Noise::default()
            };
            let spread = |c: Px| {
                let most = c[0].max(c[1]).max(c[2]);
                most - c[0].min(c[1]).min(c[2])
            };
            (0..400)
                .map(|i| spread(n.at(i as f32 / 399.0)))
                .fold(0.0, f32::max)
        };
        assert!(vivid(false) > 0.75);
        assert!(vivid(true) < 0.701);
    }
}
