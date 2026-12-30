//! The adjustments of 2026: Light, and Color and Vibrance. The sliders are
//! named as photographers know them; the arithmetic is Photogon's own.

use serde::{Deserialize, Serialize};

/// Exposure in stops; the rest from -100 to 100.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Light {
    pub exposure: f32,
    pub contrast: i32,
    pub highlights: i32,
    pub shadows: i32,
    pub whites: i32,
    pub blacks: i32,
}

/// Everything from -100 to 100. Warm and magenta are above zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorVibrance {
    pub temperature: i32,
    pub tint: i32,
    pub vibrance: i32,
    pub saturation: i32,
}

/// From the picture's values to amounts of light, and back.
fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

pub(super) fn lum(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

const STEPS: usize = 1024;

/// More light in linear light. Brightening rolls off toward white instead of
/// running into it.
fn expose(v: f32, gain: f32) -> f32 {
    if gain <= 1.0 || v >= 1.0 {
        return v * gain;
    }
    1.0 - (1.0 - v.max(0.0)).powf(gain)
}

impl Light {
    /// Where the brightness `l` goes, both from 0 to 1.
    fn tone(&self, l: f32) -> f32 {
        let part = |v: i32| v as f32 / 100.0;
        // One hump over the dark or the light side, 1 at its top.
        const TOP: f32 = 9.481_481;
        let mut l = l.clamp(0.0, 1.0);
        let k = part(self.contrast);
        l += (l * l * (3.0 - 2.0 * l) - l) * if k > 0.0 { k * 1.2 } else { k };
        let l0 = l.clamp(0.0, 1.0);
        let (h, s) = (part(self.highlights), part(self.shadows));
        let high = TOP * l0.powi(3) * (1.0 - l0);
        let low = TOP * l0 * (1.0 - l0).powi(3);
        l += h * high * if h > 0.0 { 0.10 } else { 0.18 };
        l += s * low * if s > 0.0 { 0.18 } else { 0.10 };
        let w = part(self.whites);
        l += w * 0.28 * l0.powi(3);
        l += part(self.blacks) * 0.16 * (1.0 - l0).powi(4);
        l.clamp(0.0, 1.0)
    }

    /// `tone` for every brightness. Sliders that pull against each other
    /// flatten a part of it, but never turn light and dark round.
    pub(super) fn tones(&self) -> Vec<f32> {
        let mut most = 0.0f32;
        (0..=STEPS)
            .map(|i| {
                most = most.max(self.tone(i as f32 / STEPS as f32));
                most
            })
            .collect()
    }

    /// Where a gray goes, from 0 to 255.
    pub(crate) fn gray(&self, v: u8) -> u8 {
        let out = self.map([f32::from(v) / 255.0; 3], &self.tones())[0];
        (out.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
    }

    pub(super) fn map(&self, c: [f32; 3], tones: &[f32]) -> [f32; 3] {
        let gain = 2f32.powf(self.exposure);
        let mut c = c;
        if self.exposure != 0.0 {
            c = c.map(|v| linear_to_srgb(expose(srgb_to_linear(v), gain)));
        }
        let l = lum(c);
        let at = l.clamp(0.0, 1.0) * STEPS as f32;
        let i = (at as usize).min(STEPS - 1);
        let to = tones[i] + (tones[i + 1] - tones[i]) * (at - i as f32);
        if l < 1e-4 {
            return c.map(|v| v + to - l);
        }
        // The colour keeps its hue and saturation; what would be brighter
        // than white goes toward white instead.
        let scaled = c.map(|v| v * to / l);
        let most = scaled.iter().copied().fold(0.0, f32::max);
        if most <= 1.0 || most <= to {
            return scaled;
        }
        let t = (1.0 - to) / (most - to);
        scaled.map(|v| to + (v - to) * t)
    }
}

/// How strongly full temperature and full tint act, as powers of e.
const WARM: f32 = 0.5;
const TINT: f32 = 0.35;

impl ColorVibrance {
    /// The white balance as gains in linear light.
    fn gains(&self) -> [f32; 3] {
        let (w, t) = (
            self.temperature as f32 / 100.0 * WARM,
            self.tint as f32 / 100.0 * TINT,
        );
        let g = [w.exp(), (-t).exp(), (-w).exp()];
        // White keeps its brightness.
        let keep = 1.0 / lum(g);
        g.map(|v| v * keep)
    }

    pub(super) fn map(&self, c: [f32; 3]) -> [f32; 3] {
        let mut c = c;
        if (self.temperature, self.tint) != (0, 0) {
            let g = self.gains();
            c = std::array::from_fn(|i| linear_to_srgb(srgb_to_linear(c[i]) * g[i]));
        }
        c
    }

    /// Sets temperature and tint so that `sample` turns gray.
    pub fn balance(&mut self, sample: [f32; 3]) {
        let [r, g, b] = sample.map(|v| srgb_to_linear(v.clamp(0.0, 1.0)).max(1e-4).ln());
        let w = (b - r) / (2.0 * WARM);
        let t = (g - (r + b) / 2.0) / TINT;
        let whole = |v: f32| (v * 100.0).round().clamp(-100.0, 100.0) as i32;
        (self.temperature, self.tint) = (whole(w), whole(t));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32, by: f32) -> bool {
        (a - b).abs() <= by
    }

    #[test]
    fn nothing_moved_changes_nothing() {
        let c = [0.2, 0.5, 0.8];
        let light = Light::default().map(c, &Light::default().tones());
        let color = ColorVibrance::default().map(c);
        for i in 0..3 {
            assert!(near(light[i], c[i], 1e-5) && near(color[i], c[i], 1e-5));
        }
    }

    #[test]
    fn tones_never_turn_round() {
        let ends = [-100, 100];
        for (h, s) in ends.iter().flat_map(|h| ends.map(|s| (*h, s))) {
            for (w, b) in ends.iter().flat_map(|w| ends.map(|b| (*w, b))) {
                let light = Light {
                    highlights: h,
                    shadows: s,
                    whites: w,
                    blacks: b,
                    ..Light::default()
                };
                let steps = light.tones();
                let falls = steps.windows(2).any(|p| p[1] < p[0]);
                assert!(!falls, "{light:?}");
            }
        }
    }

    #[test]
    fn each_slider_works_on_its_own_part() {
        let of = |f: fn(&mut Light)| {
            let mut l = Light::default();
            f(&mut l);
            l
        };
        let shadows = of(|l| l.shadows = 100);
        assert!(shadows.tone(0.25) > 0.38 && near(shadows.tone(0.9), 0.9, 0.01));
        let high = of(|l| l.highlights = -100);
        assert!(high.tone(0.75) < 0.62 && near(high.tone(0.1), 0.1, 0.01));
        let whites = of(|l| l.whites = 100);
        assert!(whites.tone(0.9) >= 1.0 && near(whites.tone(0.2), 0.2, 0.01));
        let blacks = of(|l| l.blacks = -100);
        assert!(blacks.tone(0.05) <= 0.0 && near(blacks.tone(0.8), 0.8, 0.01));
        let two = Light {
            exposure: 1.0,
            ..Light::default()
        };
        let out = two.map([0.5, 0.5, 0.5], &two.tones());
        assert!(out[0] > 0.65 && out[0] < 0.8, "a stop up: {out:?}");
        assert!(two.map([0.98; 3], &two.tones())[0] < 1.0, "it rolls off");
    }

    #[test]
    fn the_eyedropper_makes_its_colour_gray() {
        let mut v = ColorVibrance::default();
        for sample in [[0.6, 0.5, 0.45], [0.4, 0.5, 0.52]] {
            v.balance(sample);
            let out = v.map(sample);
            let spread = out.iter().fold(0.0, |m: f32, c| m.max((c - out[0]).abs()));
            assert!(spread < 0.01, "{sample:?} became {out:?}");
        }
        let warm = ColorVibrance {
            temperature: 50,
            ..ColorVibrance::default()
        };
        let out = warm.map([0.5; 3]);
        assert!(out[0] > 0.5 && out[2] < 0.5);
    }
}
