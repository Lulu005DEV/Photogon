//! A small drawing surface for brush tips: dots, tapering strokes, shapes
//! given by a formula, and the noise that roughens them.

use std::sync::Arc;

use crate::paint::Mask;

/// Pixels along each side of a drawn tip.
pub const SIDE: usize = 192;

/// Coordinates run from -1 to 1 across the sheet; 1 is full strength.
pub struct Sheet {
    data: Vec<f32>,
}

fn to_unit(i: usize) -> f32 {
    (i as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0
}

/// 0 below `a`, 1 above `b`, smooth between. Works for `a > b` too.
pub fn ease(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(974_711);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65_535.0
}

/// Smooth noise, 0 to 1, with one bump for each whole number.
pub fn noise(x: f32, y: f32, seed: u32) -> f32 {
    repeating(x, y, 1e6, seed)
}

/// Noise that starts again after `period` bumps, for tiles.
pub fn repeating(x: f32, y: f32, period: f32, seed: u32) -> f32 {
    let wrap = |v: i32| v.rem_euclid(period as i32);
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (x - x0, y - y0);
    let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let (xa, ya) = (wrap(x0 as i32), wrap(y0 as i32));
    let (xb, yb) = (wrap(x0 as i32 + 1), wrap(y0 as i32 + 1));
    let top = hash(xa, ya, seed) * (1.0 - tx) + hash(xb, ya, seed) * tx;
    let low = hash(xa, yb, seed) * (1.0 - tx) + hash(xb, yb, seed) * tx;
    top * (1.0 - ty) + low * ty
}

/// Noise with detail at four sizes, 0 to 1.
pub fn rough(x: f32, y: f32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let (mut size, mut share) = (1.0, 0.5333);
    for i in 0..4 {
        sum += noise(x * size, y * size, seed.wrapping_add(i)) * share;
        size *= 2.0;
        share *= 0.5;
    }
    sum.clamp(0.0, 1.0)
}

impl Sheet {
    pub fn blank() -> Self {
        Self {
            data: vec![0.0; SIDE * SIDE],
        }
    }

    /// Every pixel from a formula, looked up four times for smooth edges.
    pub fn from(f: impl Fn(f32, f32) -> f32) -> Self {
        let q = 0.5 / SIDE as f32;
        let data = (0..SIDE * SIDE)
            .map(|i| {
                let (x, y) = (to_unit(i % SIDE), to_unit(i / SIDE));
                let sum = f(x - q, y - q) + f(x + q, y - q) + f(x - q, y + q) + f(x + q, y + q);
                (sum / 4.0).clamp(0.0, 1.0)
            })
            .collect();
        Self { data }
    }

    /// A round spot. `soft` is the share of its radius that fades out.
    pub fn dot(&mut self, x: f32, y: f32, r: f32, soft: f32, strength: f32) {
        let pixel = 2.0 / SIDE as f32;
        let edge = (r * soft).max(pixel);
        let to = |v: f32| ((v + 1.0) / 2.0 * SIDE as f32).clamp(0.0, SIDE as f32) as usize;
        for j in to(y - r - pixel)..to(y + r + 2.0 * pixel) {
            for i in to(x - r - pixel)..to(x + r + 2.0 * pixel) {
                let d = (to_unit(i) - x).hypot(to_unit(j) - y);
                let v = strength * ease(r, r - edge, d);
                let cell = &mut self.data[j * SIDE + i];
                *cell = cell.max(v);
            }
        }
    }

    /// A stroke from `a` to `b` that tapers from `wide` to nothing, bowed
    /// sideways by `bend`.
    pub fn blade(&mut self, a: (f32, f32), b: (f32, f32), bend: f32, wide: f32, strength: f32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let steps = (dx.hypot(dy) * SIDE as f32 / 2.0).ceil().max(2.0) as usize;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let bow = bend * 4.0 * t * (1.0 - t);
            let at = (a.0 + dx * t - dy * bow, a.1 + dy * t + dx * bow);
            self.dot(at.0, at.1, wide * (1.0 - 0.92 * t), 0.4, strength);
        }
    }

    /// Changes every value by a formula of its place and what is there.
    pub fn each(mut self, f: impl Fn(f32, f32, f32) -> f32) -> Self {
        for (i, v) in self.data.iter_mut().enumerate() {
            *v = f(to_unit(i % SIDE), to_unit(i / SIDE), *v).clamp(0.0, 1.0);
        }
        self
    }

    pub fn tip(self) -> Arc<Mask> {
        Arc::new(Mask {
            w: SIDE as u32,
            h: SIDE as u32,
            data: self.data.iter().map(|v| (v * 255.0 + 0.5) as u8).collect(),
        })
    }
}
