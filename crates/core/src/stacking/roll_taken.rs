//! A picture that is read at places between its pixels while pictures are
//! rolled out.

use crate::depth::Px;
use crate::transfer::{linear_to_srgb, srgb_to_linear};
use rayon::prelude::*;

/// How dark the corners of a picture are: 1 + a r² + b r⁴, where r is 1 half
/// the longer side from the middle.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Falloff(pub f64, pub f64);

impl Falloff {
    pub(super) fn at(self, r2: f64) -> f64 {
        (1.0 + self.0 * r2 + self.1 * r2 * r2).clamp(0.25, 1.5)
    }
}

/// A picture to read from between its pixels, multiplied by opacity.
pub(super) struct Taken {
    pub(super) w: usize,
    pub(super) h: usize,
    pub(super) px: Vec<[u16; 4]>,
}

impl Taken {
    pub(super) fn new(px: &[Px], w: usize) -> Self {
        let pack = |p: &Px| {
            let a = p[3].clamp(0.0, 1.0);
            let v = |c: f32| ((c * a).clamp(0.0, 1.0) * 65535.0 + 0.5) as u16;
            [v(p[0]), v(p[1]), v(p[2]), (a * 65535.0 + 0.5) as u16]
        };
        Self {
            w,
            h: px.len() / w.max(1),
            px: px.par_iter().map(pack).collect(),
        }
    }

    /// The color at a place from the middle, by a cubic through 16 pixels.
    pub(super) fn at(&self, p: (f64, f64), half: f64, falloff: Option<Falloff>) -> Px {
        let (x, y) = (
            p.0 + self.w as f64 / 2.0 - 0.5,
            p.1 + self.h as f64 / 2.0 - 0.5,
        );
        if x < -0.5 || y < -0.5 || x > self.w as f64 - 0.5 || y > self.h as f64 - 0.5 {
            return [0.0; 4];
        }
        let (x0, y0) = (x.floor(), y.floor());
        let weights = |t: f32| {
            let (t2, t3) = (t * t, t * t * t);
            [
                -0.5 * t3 + t2 - 0.5 * t,
                1.5 * t3 - 2.5 * t2 + 1.0,
                -1.5 * t3 + 2.0 * t2 + 0.5 * t,
                0.5 * t3 - 0.5 * t2,
            ]
        };
        let (wx, wy) = (weights((x - x0) as f32), weights((y - y0) as f32));
        let mut sum = [0.0f32; 4];
        for (j, wy) in wy.iter().enumerate() {
            let sy = (y0 as i64 + j as i64 - 1).clamp(0, self.h as i64 - 1) as usize;
            for (i, wx) in wx.iter().enumerate() {
                let sx = (x0 as i64 + i as i64 - 1).clamp(0, self.w as i64 - 1) as usize;
                let c = self.px[sy * self.w + sx];
                for k in 0..4 {
                    sum[k] += f32::from(c[k]) * wx * wy;
                }
            }
        }
        let a = (sum[3] / 65535.0).clamp(0.0, 1.0);
        if a <= 0.0 {
            return [0.0; 4];
        }
        let mut out = [0, 1, 2].map(|k| (sum[k] / 65535.0 / a).clamp(0.0, 1.0));
        if let Some(f) = falloff {
            let by = 1.0 / f.at((p.0 * p.0 + p.1 * p.1) / (half * half)) as f32;
            out = out.map(|v| linear_to_srgb(srgb_to_linear(v) * by).min(1.0));
        }
        // The edge is soft by half a pixel, so that it does not show teeth.
        let deep = (x + 1.0)
            .min(y + 1.0)
            .min(self.w as f64 - x)
            .min(self.h as f64 - y);
        [out[0], out[1], out[2], a * deep.clamp(0.0, 1.0) as f32]
    }
}
