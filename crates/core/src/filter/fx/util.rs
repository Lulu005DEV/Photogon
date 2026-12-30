//! Small helpers the table-driven filters share.

use rayon::prelude::*;

use crate::filter::Image;

pub fn luma(p: [f32; 4]) -> f32 {
    // Premultiplied colour over alpha gives the straight brightness.
    if p[3] <= 1e-6 {
        return 0.0;
    }
    (0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]) / p[3]
}

/// A repeatable pseudo-random value in 0..1 for a position and stream, so
/// previews and the final result agree.
pub fn random(x: i32, y: i32, stream: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77)
        ^ stream.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// Evaluates `f` for every pixel position (local coordinates) in parallel.
pub fn map(image: &Image, f: impl Fn(isize, isize) -> [f32; 4] + Sync) -> Vec<[f32; 4]> {
    (0..image.data.len())
        .into_par_iter()
        .map(|i| f((i % image.width) as isize, (i / image.width) as isize))
        .collect()
}

/// Bilinear read at a fractional local position; edges repeat outwards.
pub fn bilinear(image: &Image, x: f32, y: f32) -> [f32; 4] {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (xi, yi) = (x0 as isize, y0 as isize);
    let (a, b) = (image.at(xi, yi), image.at(xi + 1, yi));
    let (c, d) = (image.at(xi, yi + 1), image.at(xi + 1, yi + 1));
    std::array::from_fn(|i| {
        let top = a[i] + (b[i] - a[i]) * fx;
        let bottom = c[i] + (d[i] - c[i]) * fx;
        top + (bottom - top) * fy
    })
}

/// The average of premultiplied samples, each with a weight.
#[derive(Default)]
pub struct Mix {
    sum: [f32; 4],
    weight: f32,
    taken: u32,
    turned_away: u32,
}

impl Mix {
    pub fn add(&mut self, p: [f32; 4], w: f32) {
        self.sum.iter_mut().zip(p).for_each(|(s, v)| *s += v * w);
        self.weight += w;
        self.taken += 1;
    }

    /// Counts a sample that was left out.
    pub fn reject(&mut self) {
        self.turned_away += 1;
    }

    /// The share of samples that were left out.
    pub fn rejected(&self) -> f32 {
        self.turned_away as f32 / (self.taken + self.turned_away).max(1) as f32
    }

    pub fn done(&self, fallback: [f32; 4]) -> [f32; 4] {
        if self.weight <= 0.0 {
            fallback
        } else {
            self.sum.map(|s| s / self.weight)
        }
    }
}

/// Colour and alpha kept consistent: colour never exceeds alpha.
pub fn bounded(p: [f32; 4]) -> [f32; 4] {
    let a = p[3].clamp(0.0, 1.0);
    [
        p[0].clamp(0.0, a),
        p[1].clamp(0.0, a),
        p[2].clamp(0.0, a),
        a,
    ]
}
