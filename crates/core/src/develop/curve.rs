//! The curve: four regions with movable borders, then points for all colors
//! and for each.

use super::settings::Curve;
use crate::adjust::spline_fn;

const STEPS: usize = 1024;

pub struct Curves(Option<[Vec<f32>; 3]>);

/// The curve of the four regions alone, 0 to 1.
pub fn regions(c: &Curve, x: f32) -> f32 {
    let [high, light, dark, shadow] = c.regions;
    let s = c.splits.map(|v| v / 100.0);
    let edges = [0.0, s[0], s[1], s[2], 1.0];
    let mut y = x;
    for (i, v) in [shadow, dark, light, high].into_iter().enumerate() {
        let (from, to) = (edges[i], edges[i + 1]);
        let middle = (from + to) / 2.0;
        let wide = (to - from).max(0.05);
        let away = (x - middle) / wide;
        y += v / 100.0 * 0.62 * wide * (-away * away * 1.6).exp();
    }
    let ends = (4.0 * x * (1.0 - x)).max(0.0).sqrt();
    (x + (y - x) * ends).clamp(0.0, 1.0)
}

impl Curves {
    pub fn new(c: &Curve) -> Self {
        let straight = |p: &Vec<(u8, u8)>| p.len() < 2 || p[..] == [(0, 0), (255, 255)];
        if c.regions == [0.0; 4] && c.points.iter().all(straight) {
            return Self(None);
        }
        let points = |i: usize| (!straight(&c.points[i])).then(|| spline_fn(&c.points[i]));
        let all = points(0);
        Self(Some(std::array::from_fn(|k| {
            let own = points(k + 1);
            (0..=STEPS)
                .map(|i| {
                    let mut v = regions(c, i as f32 / STEPS as f32);
                    if let Some(f) = &all {
                        v = (f(v * 255.0) / 255.0).clamp(0.0, 1.0);
                    }
                    if let Some(f) = &own {
                        v = (f(v * 255.0) / 255.0).clamp(0.0, 1.0);
                    }
                    v
                })
                .collect()
        })))
    }

    pub fn apply(&self, c: [f32; 3]) -> [f32; 3] {
        let Some(tables) = &self.0 else {
            return c;
        };
        std::array::from_fn(|k| {
            let x = c[k].clamp(0.0, 1.0) * STEPS as f32;
            let i = (x as usize).min(STEPS - 1);
            let (a, b) = (tables[k][i], tables[k][i + 1]);
            a + (b - a) * (x - i as f32)
        })
    }
}
