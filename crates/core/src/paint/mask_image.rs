//! Small greyscale images a brush uses: a sampled tip, a texture, a second tip.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::color::Rgba8;

/// Largest edge of a brush image, in pixels.
pub const MAX_MASK: u32 = 5000;

/// A greyscale image, 255 is full strength.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mask {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

impl Mask {
    /// `None` if the size is zero, too big, or does not match the data.
    pub fn new(w: u32, h: u32, data: Vec<u8>) -> Option<Self> {
        let ok = w > 0 && h > 0 && w <= MAX_MASK && h <= MAX_MASK;
        (ok && data.len() == (w as usize) * (h as usize)).then_some(Self { w, h, data })
    }

    /// Brightness of a picture, darker is stronger (as a stamp on white
    /// paper). Transparent pixels count as white. `None` if it does not fit.
    pub fn from_ink(w: u32, h: u32, pixels: &[Rgba8]) -> Option<Self> {
        let data = pixels
            .iter()
            .map(|p| {
                let grey =
                    (u32::from(p[0]) * 299 + u32::from(p[1]) * 587 + u32::from(p[2]) * 114) / 1000;
                let ink = 255 - grey as u8;
                (u32::from(ink) * u32::from(p[3]) / 255) as u8
            })
            .collect();
        Self::new(w, h, data)
    }

    fn at(&self, x: i64, y: i64) -> f32 {
        if x < 0 || y < 0 || x >= i64::from(self.w) || y >= i64::from(self.h) {
            return 0.0;
        }
        f32::from(self.data[(y as usize) * (self.w as usize) + x as usize]) / 255.0
    }

    /// Bilinear value at a point of the image (pixel centres at +0.5).
    /// Outside the image the value is zero.
    pub fn sample(&self, x: f32, y: f32) -> f32 {
        let (fx, fy) = (x - 0.5, y - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let top = self.at(x0, y0) * (1.0 - tx) + self.at(x0 + 1, y0) * tx;
        let bottom = self.at(x0, y0 + 1) * (1.0 - tx) + self.at(x0 + 1, y0 + 1) * tx;
        top * (1.0 - ty) + bottom * ty
    }

    /// Like `sample`, but the image repeats in every direction.
    pub fn sample_tiled(&self, x: f32, y: f32) -> f32 {
        let (w, h) = (self.w as f32, self.h as f32);
        let (fx, fy) = (x - 0.5, y - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let wrap = |v: f32, n: f32| v.rem_euclid(n) as i64;
        let (a, b) = (wrap(x0, w), wrap(x0 + 1.0, w));
        let (c, d) = (wrap(y0, h), wrap(y0 + 1.0, h));
        let top = self.at(a, c) * (1.0 - tx) + self.at(b, c) * tx;
        let bottom = self.at(a, d) * (1.0 - tx) + self.at(b, d) * tx;
        top * (1.0 - ty) + bottom * ty
    }

    /// Soft value noise that repeats, used when a texture is switched on and
    /// no picture was chosen.
    pub fn noise(size: u32, seed: u32) -> Self {
        let size = size.clamp(4, 512);
        let cell = (size / 8).max(1);
        let grid = (size / cell) as usize + 1;
        let mut state = seed.max(1);
        let lattice: Vec<f32> = (0..grid * grid)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                (state % 1000) as f32 / 999.0
            })
            .collect();
        let at = |x: usize, y: usize| lattice[(y % (grid - 1)) * grid + x % (grid - 1)];
        let mut data = Vec::with_capacity((size * size) as usize);
        for y in 0..size {
            for x in 0..size {
                let (gx, gy) = ((x / cell) as usize, (y / cell) as usize);
                let (tx, ty) = (
                    (x % cell) as f32 / cell as f32,
                    (y % cell) as f32 / cell as f32,
                );
                let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
                let top = at(gx, gy) * (1.0 - tx) + at(gx + 1, gy) * tx;
                let bottom = at(gx, gy + 1) * (1.0 - tx) + at(gx + 1, gy + 1) * tx;
                data.push(((top * (1.0 - ty) + bottom * ty) * 255.0) as u8);
            }
        }
        Self {
            w: size,
            h: size,
            data,
        }
    }
}

/// The pictures a brush draws with. Kept apart from the settings so those
/// stay small and copyable.
#[derive(Clone, Debug, Default)]
pub struct BrushImages {
    /// The tip, when the brush uses a sampled one.
    pub tip: Option<Arc<Mask>>,
    /// The texture, when none is given a built-in noise is used.
    pub texture: Option<Arc<Mask>>,
    /// The second tip of a dual brush; none means a round one.
    pub dual: Option<Arc<Mask>>,
}

/// A pattern as a texture: light lets paint through.
pub fn texture_of(p: &crate::fill::Pattern) -> Option<Mask> {
    let light = p.pixels.iter().map(|c| {
        let v = u32::from(c[0]) * 299 + u32::from(c[1]) * 587 + u32::from(c[2]) * 114;
        (v / 1000) as u8
    });
    Mask::new(p.w, p.h, light.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_blends_neighbours_and_stops_at_the_edge() {
        let m = Mask::new(2, 1, vec![0, 255]).unwrap();
        assert!((m.sample(1.0, 0.5) - 0.5).abs() < 1e-3);
        assert_eq!(m.sample(-3.0, 0.5), 0.0);
        assert!((m.sample(1.5, 0.5) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn tiled_sampling_repeats() {
        let m = Mask::new(2, 2, vec![0, 255, 255, 0]).unwrap();
        let a = m.sample_tiled(0.5, 0.5);
        assert!((a - m.sample_tiled(4.5, 6.5)).abs() < 1e-3);
    }

    #[test]
    fn ink_is_dark_on_white() {
        let m = Mask::from_ink(2, 1, &[[0, 0, 0, 255], [255, 255, 255, 255]]).unwrap();
        assert_eq!(m.data, vec![255, 0]);
    }

    #[test]
    fn noise_is_the_same_for_the_same_seed() {
        assert_eq!(Mask::noise(32, 5), Mask::noise(32, 5));
        assert_ne!(Mask::noise(32, 5), Mask::noise(32, 6));
    }
}
