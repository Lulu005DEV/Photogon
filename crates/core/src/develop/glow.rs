//! Glow: light that spreads from the bright parts. It is worked out on a
//! small copy, as it has no detail.

use rayon::prelude::*;

use super::area::Field;
use super::settings::{Glow, GlowKind};
use super::space::{decode, encode, smooth};

pub struct Spread {
    planes: [Field; 3],
    kind: GlowKind,
    amount: f32,
}

/// Runs along a line both ways, fading.
fn along(f: &Field, angle: f32, long: f32) -> Field {
    let (sin, cos) = angle.to_radians().sin_cos();
    let steps = (long * 2.0).ceil().clamp(1.0, 600.0) as i32;
    let (w, h) = (f.w as f32, f.h as f32);
    Field::from(f.w, f.h, |i| {
        let (x, y) = ((i % f.w) as f32 + 0.5, (i / f.w) as f32 + 0.5);
        let (mut sum, mut all) = (0.0, 0.0);
        for s in -steps..=steps {
            let t = s as f32 / 2.0;
            let (u, v) = (x + cos * t, y - sin * t);
            if u < 0.0 || v < 0.0 || u > w || v > h {
                continue;
            }
            let k = (-(t / long * 2.0).abs()).exp();
            sum += k * f.at(u / w, v / h);
            all += k;
        }
        sum / all.max(1e-6)
    })
}

impl Spread {
    /// `small` is the picture as it is shown (sRGB), reduced to `w` by `h`.
    pub fn new(g: &Glow, small: &[[f32; 3]], w: usize, h: usize) -> Option<Self> {
        if g.amount <= 0.0 {
            return None;
        }
        let from = g.range / 100.0 * 0.9;
        let whole = g.kind == GlowKind::Diffusion;
        let light = |k: usize| {
            Field::from(w, h, |i| {
                let c = small[i];
                let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
                let part = if whole {
                    1.0
                } else {
                    smooth(from, from + 0.35, y)
                };
                decode(c[k]) * part
            })
        };
        let long = w.max(h) as f32;
        let size = (0.004 + 0.10 * (g.size / 100.0).powf(1.5)) * long;
        let tint = match g.kind {
            // Film glows red round bright lights.
            GlowKind::Halation => [1.0, 0.32, 0.08],
            GlowKind::Streak => [0.75, 0.9, 1.0],
            _ => [1.0; 3],
        };
        let warm = g.warmth / 100.0;
        let tint = [
            tint[0] * (1.0 + 0.3 * warm),
            tint[1],
            tint[2] * (1.0 - 0.45 * warm),
        ];
        let planes = std::array::from_fn(|k| {
            let own = light(k);
            let out = match g.kind {
                GlowKind::Bloom | GlowKind::Diffusion => {
                    // Close and far together fall off as light does in a lens.
                    let (a, b) = (own.blur(size * 0.35), own.blur(size));
                    a.with(&b, |a, b| 0.45 * a + 0.55 * b)
                }
                GlowKind::Halation => own.blur(size * 0.5),
                GlowKind::Motion => along(&own, g.angle, size * 2.5),
                GlowKind::Streak => along(&own.blur(0.8), g.angle, size * 4.0),
            };
            Field::from(w, h, |i| out.v[i] * tint[k])
        });
        Some(Self {
            planes,
            kind: g.kind,
            amount: g.amount / 100.0,
        })
    }

    /// Adds it to a pixel as shown, at 0 to 1 across and down.
    pub fn lay(&self, c: [f32; 3], u: f32, v: f32) -> [f32; 3] {
        let g: [f32; 3] = std::array::from_fn(|k| self.planes[k].at(u, v).max(0.0));
        let strong = match self.kind {
            GlowKind::Bloom => 1.3,
            GlowKind::Diffusion => 0.6,
            GlowKind::Halation => 1.8,
            GlowKind::Motion => 1.8,
            GlowKind::Streak => 4.0,
        } * self.amount;
        std::array::from_fn(|k| {
            let light = decode(c[k]);
            // Light on light: never beyond white.
            encode(1.0 - (1.0 - light) * (-g[k] * strong).exp())
        })
    }
}

/// Lays it over a block of pixels whose corner is at `(x, y)` of `all`.
pub fn lay_over(s: &Spread, px: &mut [[f32; 4]], w: usize, (x, y): (f32, f32), all: (f32, f32)) {
    px.par_chunks_mut(w).enumerate().for_each(|(j, row)| {
        let v = (y + j as f32 + 0.5) / all.1;
        for (i, p) in row.iter_mut().enumerate() {
            let c = s.lay([p[0], p[1], p[2]], (x + i as f32 + 0.5) / all.0, v);
            (p[0], p[1], p[2]) = (c[0], c[1], c[2]);
        }
    });
}
