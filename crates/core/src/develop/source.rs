//! The picture that is developed: linear working colors with room above
//! white, at full size and at every half of it.

use std::sync::OnceLock;

use rayon::prelude::*;

use super::space::{FROM_SRGB, decode, times};
use crate::depth::Px;

/// The brightest light that is kept, where 1 is white.
const ROOM: f32 = 16.0;

/// One size of the picture. Four numbers a pixel, multiplied by its opacity
/// and kept as square roots, which spares the shadows.
pub struct Level {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u16; 4]>,
}

fn put(v: f32) -> u16 {
    ((v / ROOM).clamp(0.0, 1.0).sqrt() * 65535.0 + 0.5) as u16
}

fn table() -> &'static [f32] {
    static TABLE: OnceLock<Vec<f32>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let one = |i: u32| (i as f32 / 65535.0).powi(2) * ROOM;
        (0..=65535).map(one).collect()
    })
}

impl Level {
    pub fn get(&self, x: i64, y: i64) -> Px {
        let x = x.clamp(0, self.w as i64 - 1) as usize;
        let y = y.clamp(0, self.h as i64 - 1) as usize;
        let t = table();
        self.px[y * self.w + x].map(|v| t[usize::from(v)])
    }

    /// Between the pixels; nothing outside the picture.
    pub fn between(&self, x: f32, y: f32) -> Px {
        if x < -0.5 || y < -0.5 || x > self.w as f32 - 0.5 || y > self.h as f32 - 0.5 {
            return [0.0; 4];
        }
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        if fx < 1e-3 && fy < 1e-3 {
            return self.get(x0, y0);
        }
        let (wx, wy) = (weights(fx), weights(fy));
        let mut out = [0.0; 4];
        for (j, b) in wy.iter().enumerate() {
            for (i, a) in wx.iter().enumerate() {
                let p = self.get(x0 + i as i64 - 1, y0 + j as i64 - 1);
                (0..4).for_each(|k| out[k] += a * b * p[k]);
            }
        }
        out.map(|v| v.max(0.0))
    }

    fn half(&self) -> Self {
        let (w, h) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let mut px = vec![[0u16; 4]; w * h];
        px.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            for (x, out) in row.iter_mut().enumerate() {
                let (x, y) = (2 * x as i64, 2 * y as i64);
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| self.get(x + a, y + b));
                *out = std::array::from_fn(|k| put(four.iter().map(|p| p[k]).sum::<f32>() / 4.0));
            }
        });
        Self { w, h, px }
    }
}

/// Catmull-Rom.
fn weights(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        0.5 * (-t + 2.0 * t2 - t3),
        0.5 * (2.0 - 5.0 * t2 + 3.0 * t3),
        0.5 * (t + 4.0 * t2 - 3.0 * t3),
        0.5 * (t3 - t2),
    ]
}

pub struct Source {
    /// Full size first.
    pub levels: Vec<Level>,
    /// Temperature and tint of the camera's own white balance.
    pub as_shot: Option<[f32; 2]>,
    /// What the light is multiplied by before anything else.
    pub gain: f32,
}

impl Source {
    /// From the full size: working colors, multiplied by opacity.
    pub fn new(w: usize, h: usize, px: Vec<[u16; 4]>) -> Self {
        let mut levels = vec![Level { w, h, px }];
        while let Some(half) = levels
            .last()
            .filter(|l| l.w.max(l.h) > 256)
            .map(Level::half)
        {
            levels.push(half);
        }
        Self {
            levels,
            as_shot: None,
            gain: 1.0,
        }
    }

    /// From pixels as a layer has them. `linear`: they are linear light.
    pub fn from_layer(w: usize, h: usize, px: &[Px]) -> Self {
        let all = px.par_iter().map(|p| {
            let c = times(&FROM_SRGB, [p[0], p[1], p[2]].map(|v| decode(v.max(0.0))));
            [c[0] * p[3], c[1] * p[3], c[2] * p[3], p[3]].map(put)
        });
        Self::new(w, h, all.collect())
    }

    /// From light: linear working colors.
    pub fn pack(c: [f32; 3]) -> [u16; 4] {
        [put(c[0]), put(c[1]), put(c[2]), put(1.0)]
    }

    pub fn size(&self) -> (usize, usize) {
        (self.levels[0].w, self.levels[0].h)
    }

    /// Whether anything may be brighter than white.
    pub fn is_raw(&self) -> bool {
        self.as_shot.is_some()
    }

    /// The smallest level that still has `scale` pixels to one of the full
    /// size, and its own scale.
    pub fn level(&self, scale: f32) -> (&Level, f32) {
        let mut at = 0;
        while at + 1 < self.levels.len() && 0.5f32.powi(at as i32 + 1) >= scale * 0.999 {
            at += 1;
        }
        let level = &self.levels[at];
        (level, level.w as f32 / self.levels[0].w as f32)
    }
}
