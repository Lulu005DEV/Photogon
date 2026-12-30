//! Repeating patterns: a few built in, and ones defined from the picture.

use std::sync::Arc;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use super::tiling::{Upright, sample};
use crate::color::{Rgba8, to_f32};
use crate::depth::Px;
use crate::geom::IRect;

/// Largest pattern tile edge, in pixels.
pub const MAX_PATTERN: u32 = 4096;

#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub id: u32,
    pub name: String,
    pub w: u32,
    pub h: u32,
    /// Row-major, `w * h` pixels. Shared, so copying a document is cheap.
    pub pixels: Arc<Vec<Rgba8>>,
}

impl Pattern {
    /// `None` if the size is zero, too big, or does not match the pixels.
    pub fn new(id: u32, name: &str, w: u32, h: u32, pixels: Vec<Rgba8>) -> Option<Self> {
        let ok = w > 0 && h > 0 && w <= MAX_PATTERN && h <= MAX_PATTERN;
        (ok && pixels.len() == (w * h) as usize).then(|| Self {
            id,
            name: name.to_owned(),
            w,
            h,
            pixels: Arc::new(pixels),
        })
    }

    /// The pixel at (`x`, `y`) of the endless pattern.
    pub(super) fn at(&self, x: i64, y: i64) -> Px {
        let (w, h) = (i64::from(self.w), i64::from(self.h));
        let i = (y.rem_euclid(h) * w + x.rem_euclid(w)) as usize;
        to_f32(self.pixels[i])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Builtin {
    Checker,
    Stripes,
    Dots,
    Grid,
    Bricks,
    Noise,
}

impl Builtin {
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::Checker, "Checkerboard"),
        (Self::Stripes, "Diagonal stripes"),
        (Self::Dots, "Dots"),
        (Self::Grid, "Grid"),
        (Self::Bricks, "Bricks"),
        (Self::Noise, "Grain"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(b, _)| *b == self)
            .map_or("", |p| p.1)
    }

    /// The pattern tile, 16 pixels across (32 for bricks).
    pub fn pattern(self) -> Pattern {
        let size = if self == Self::Bricks { 32 } else { 16 };
        let mut pixels = Vec::with_capacity(size * size);
        for y in 0..size {
            for x in 0..size {
                let v = self.shade(x, y, size);
                pixels.push([v, v, v, 255]);
            }
        }
        let tile = Pattern::new(0, self.name(), size as u32, size as u32, pixels);
        tile.unwrap_or_else(|| Pattern {
            id: 0,
            name: String::new(),
            w: 1,
            h: 1,
            pixels: Arc::new(vec![[128, 128, 128, 255]]),
        })
    }

    fn shade(self, x: usize, y: usize, size: usize) -> u8 {
        let on = match self {
            Self::Checker => (x / (size / 2) + y / (size / 2)).is_multiple_of(2),
            Self::Stripes => (x + y) % size < size / 2,
            Self::Dots => {
                let (dx, dy) = (x as f32 - 7.5, y as f32 - 7.5);
                dx * dx + dy * dy < 20.0
            }
            Self::Grid => x.is_multiple_of(8) || y.is_multiple_of(8),
            Self::Bricks => {
                let row = y / 8;
                let shift = if row.is_multiple_of(2) { 0 } else { 8 };
                y.is_multiple_of(8) || (x + shift).is_multiple_of(16)
            }
            Self::Noise => {
                let h = (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663);
                return 70 + ((h ^ (h >> 13)).wrapping_mul(0x2C1B_3C6D) >> 24) as u8 % 120;
            }
        };
        if on { 200 } else { 60 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatternRef {
    Builtin(Builtin),
    /// A pattern defined in this document, by id.
    Doc(u32),
}

fn full() -> f32 {
    100.0
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatternFill {
    pub pattern: PatternRef,
    /// Percent of the pattern's own size, 1 to 1000.
    #[serde(default = "full")]
    pub scale: f32,
    /// Shifts the pattern, in pixels.
    #[serde(default)]
    pub phase: (i32, i32),
    /// Turns it, in degrees anticlockwise, about the corner it starts from.
    #[serde(default)]
    pub angle: f32,
    /// Starts at the canvas's corner instead of the layer's, so it stays put
    /// when the layer moves.
    #[serde(default)]
    pub unlinked: bool,
}

impl Default for PatternFill {
    fn default() -> Self {
        Self {
            pattern: PatternRef::Builtin(Builtin::Dots),
            scale: 100.0,
            phase: (0, 0),
            angle: 0.0,
            unlinked: false,
        }
    }
}

impl PatternFill {
    /// The pattern tile this refers to; a missing document pattern shows grey.
    pub fn tile(&self, library: &[Pattern]) -> Pattern {
        match self.pattern {
            PatternRef::Builtin(b) => b.pattern(),
            PatternRef::Doc(id) => library
                .iter()
                .find(|p| p.id == id)
                .cloned()
                .unwrap_or_else(|| Builtin::Noise.pattern()),
        }
    }

    /// Pattern pixels for canvas `rect`, starting from the corner of `bounds`.
    pub fn render(&self, library: &[Pattern], rect: IRect, bounds: IRect) -> Vec<Px> {
        let tile = self.tile(library);
        let scale = f64::from(self.scale.clamp(1.0, 1000.0)) / 100.0;
        let corner = if self.unlinked {
            (0, 0)
        } else {
            (bounds.x, bounds.y)
        };
        let from = (corner.0 + self.phase.0, corner.1 + self.phase.1);
        let quarters = self.angle / 90.0;
        let square = quarters.fract() == 0.0;
        let turned = quarters.rem_euclid(4.0) as i32;
        let plain = self.scale == 100.0 && square;
        let upright = (turned == 0 && square && !plain).then(|| Upright::new(&tile, scale));
        let (sin, cos) = f64::from(self.angle).to_radians().sin_cos();
        let row = |y: i32| {
            let (tile, upright) = (&tile, &upright);
            (0..rect.w).map(move |x| {
                let (dx, dy) = (rect.x + x - from.0, rect.y + y - from.1);
                if plain {
                    // Whole quarters turn the pixels themselves.
                    let (dx, dy) = match turned {
                        1 => (-dy - 1, dx),
                        2 => (-dx - 1, -dy - 1),
                        3 => (dy, -dx - 1),
                        _ => (dx, dy),
                    };
                    return tile.at(i64::from(dx), i64::from(dy));
                }
                if let Some(upright) = upright {
                    return upright.at(f64::from(dx) / scale, f64::from(dy) / scale);
                }
                let (px, py) = (f64::from(dx) + 0.5, f64::from(dy) + 0.5);
                // Screen y points down, so turning back is this way round.
                let (u, v) = (px * cos - py * sin, px * sin + py * cos);
                sample(tile, u / scale, v / scale, 1.0 / scale)
            })
        };
        (0..rect.h).into_par_iter().flat_map_iter(row).collect()
    }
}

#[cfg(test)]
#[path = "pattern_tests.rs"]
mod tests;
