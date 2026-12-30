//! The parts of the Camera Raw Filter that follow its basic sliders: haze,
//! the tone curve by regions, the color mixer and grain. All of it is
//! Photogon's own arithmetic.

use super::Values;
use crate::color::{hsl_to_rgb, rgb_to_hsl};

/// Where the settings of the curve and of the mixer begin.
const CURVE: usize = 16;
const MIXER: usize = 21;

/// The hues of the mixer's eight colours, in degrees.
const HUES: [f32; 8] = [0.0, 30.0, 60.0, 120.0, 180.0, 240.0, 280.0, 320.0];

/// Takes out (or puts in) a veil as light as the surroundings are.
pub fn dehaze(c: [f32; 3], around: f32, amount: f32) -> [f32; 3] {
    if amount == 0.0 {
        return c;
    }
    let veil = amount * 0.55 * around.clamp(0.0, 1.0);
    c.map(|v| {
        if veil > 0.0 {
            (v - veil * 0.6) / (1.0 - veil)
        } else {
            v * (1.0 + veil * 0.7) - veil * 0.6
        }
    })
}

/// Specks, the same ones each time at the same place: -0.12 to 0.12.
pub fn grain(x: f32, y: f32) -> f32 {
    let h =
        (x as i32 as u32).wrapping_mul(374_761_393) ^ (y as i32 as u32).wrapping_mul(668_265_263);
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    let one = |v: u32| (v & 0xffff) as f32 / 65535.0;
    // Two together lie closer to the middle, as film grain does.
    (one(h) + one(h >> 16) - 1.0) * 0.24
}

pub struct After {
    curve: Option<Vec<f32>>,
    mixer: Option<[[f32; 3]; 8]>,
}

impl After {
    pub fn new(v: &Values) -> Self {
        let regions = [v[CURVE + 3], v[CURVE + 2], v[CURVE + 1], v[CURVE]];
        let curve = regions.iter().any(|r| *r != 0.0).then(|| table(regions));
        let mixer: [[f32; 3]; 8] =
            std::array::from_fn(|i| std::array::from_fn(|k| v[MIXER + 3 * i + k] / 100.0));
        let mixer = mixer.iter().flatten().any(|m| *m != 0.0).then_some(mixer);
        Self { curve, mixer }
    }

    pub fn apply(&self, mut c: [f32; 3]) -> [f32; 3] {
        if let Some(t) = &self.curve {
            let last = (t.len() - 1) as f32;
            c = c.map(|v| t[(v.clamp(0.0, 1.0) * last + 0.5) as usize]);
        }
        if let Some(m) = &self.mixer {
            c = mixed(c, m);
        }
        c
    }
}

/// The curve for shadows, darks, lights and highlights, from -100 to 100.
/// Each pulls most in the middle of its quarter, and the ends stay.
fn table(regions: [f32; 4]) -> Vec<f32> {
    (0..=1023)
        .map(|i| {
            let x = i as f32 / 1023.0;
            let pull: f32 = regions
                .iter()
                .enumerate()
                .map(|(k, r)| {
                    let away = (x - (0.125 + 0.25 * k as f32)) / 0.25;
                    r / 100.0 * 0.16 * (-away * away).exp()
                })
                .sum();
            let ends = (4.0 * x * (1.0 - x)).sqrt();
            (x + pull * ends).clamp(0.0, 1.0)
        })
        .collect()
}

fn mixed(c: [f32; 3], m: &[[f32; 3]; 8]) -> [f32; 3] {
    let [r, g, b] = c.map(|v| v.clamp(0.0, 1.0));
    let (h, s, l) = rgb_to_hsl(r, g, b);
    if s < 1e-4 {
        return c;
    }
    let degrees = h * 360.0;
    // Between two of the colours, both count by how near they are.
    let i = HUES.iter().rposition(|v| *v <= degrees).unwrap_or(0);
    let (from, to) = (HUES[i], HUES.get(i + 1).copied().unwrap_or(360.0));
    let t = (degrees - from) / (to - from);
    let (a, b2) = (m[i], m[(i + 1) % 8]);
    let part = |k: usize| a[k] + (b2[k] - a[k]) * t;
    let turned = (h + part(0) * 30.0 / 360.0).rem_euclid(1.0);
    let much = (s * (1.0 + part(1))).clamp(0.0, 1.0);
    // Pale colours carry little of a hue, so their lightness moves less.
    let chroma = (r.max(g).max(b) - r.min(g).min(b)).sqrt();
    let light = (l * (1.0 + part(2) * 0.6 * chroma)).clamp(0.0, 1.0);
    let (r, g, b) = hsl_to_rgb(turned, much, light);
    [r, g, b]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mixer_changes_only_its_own_color() {
        let mut v: Values = [0.0; super::super::MAX_PARAMS];
        v[MIXER + 3 * 5 + 1] = -100.0;
        let after = After::new(&v);
        let blue = after.apply([0.1, 0.1, 0.8]);
        assert!((blue[2] - blue[0]).abs() < 0.02, "gray now: {blue:?}");
        let red = after.apply([0.8, 0.1, 0.1]);
        assert!((red[0] - 0.8).abs() < 0.01 && (red[1] - 0.1).abs() < 0.01);
    }

    #[test]
    fn the_curve_keeps_its_ends_and_lifts_its_region() {
        let mut v: Values = [0.0; super::super::MAX_PARAMS];
        v[CURVE + 1] = 100.0;
        let after = After::new(&v);
        let at = |x: f32| after.apply([x; 3])[0];
        assert!(at(0.0) < 0.01 && at(1.0) > 0.99);
        assert!(at(0.625) > 0.72, "{}", at(0.625));
        assert!(at(0.1) < 0.12);
    }
}
