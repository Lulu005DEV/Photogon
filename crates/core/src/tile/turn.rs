//! Planes turned by quarters, flipped and moved, pixel for pixel, and planes
//! filled with one value.

use std::sync::OnceLock;

use kurbo::Affine;
use rayon::prelude::*;

use super::pixels::both;
use super::{Pixels, Plane, Sheet, TILE, TILE_AREA, Texel, Tile, TileCoord, tiles_in};
use crate::geom::IRect;

/// A map under which every pixel lands exactly on the place of another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Whole {
    /// Across and down change places first.
    swap: bool,
    /// 1, or -1 where it runs the other way.
    step: (i32, i32),
    /// Where the pixel at (0, 0) goes.
    first: (i32, i32),
}

/// The nearest whole number, if `v` is one but for what sums leave over.
fn whole(v: f64) -> Option<i32> {
    ((v - v.round()).abs() < 1e-6 && v.abs() < 1e9).then_some(v.round() as i32)
}

impl Whole {
    pub fn of(map: Affine) -> Option<Self> {
        let [a, b, c, d, e, f] = map.as_coeffs();
        let one = |v: f64| ((v.abs() - 1.0).abs() < 1e-10).then_some(v.signum() as i32);
        let none = |v: f64| v.abs() < 1e-10;
        let (swap, step) = match (one(a), one(d), one(c), one(b)) {
            (Some(x), Some(y), ..) if none(b) && none(c) => (false, (x, y)),
            (.., Some(x), Some(y)) if none(a) && none(d) => (true, (x, y)),
            _ => return None,
        };
        // A pixel that runs backwards has its far side in front.
        let first = (
            whole(e)? - i32::from(step.0 < 0),
            whole(f)? - i32::from(step.1 < 0),
        );
        Some(Self { swap, step, first })
    }

    /// Where the pixel now at (`x`, `y`) comes from.
    fn source(self, x: i32, y: i32) -> (i32, i32) {
        let (u, v) = (
            (x - self.first.0) * self.step.0,
            (y - self.first.1) * self.step.1,
        );
        if self.swap { (v, u) } else { (u, v) }
    }

    fn target(self, x: i32, y: i32) -> (i32, i32) {
        let (u, v) = if self.swap { (y, x) } else { (x, y) };
        (
            u * self.step.0 + self.first.0,
            v * self.step.1 + self.first.1,
        )
    }

    fn rect(r: IRect, to: impl Fn(i32, i32) -> (i32, i32)) -> IRect {
        if r.is_empty() {
            return IRect::EMPTY;
        }
        let (a, b) = (to(r.x, r.y), to(r.right() - 1, r.bottom() - 1));
        let (x, y) = (a.0.min(b.0), a.1.min(b.1));
        IRect::from_corners(x, y, a.0.max(b.0) + 1, a.1.max(b.1) + 1)
    }
}

impl<P: Texel> Plane<P> {
    /// What lies in `bounds`, moved. `tidy` goes over the pixels of each tile.
    fn moved(&self, how: Whole, bounds: IRect, tidy: impl Fn(&mut [P]) + Sync) -> Self {
        let to = Whole::rect(bounds, |x, y| how.target(x, y));
        let coords: Vec<TileCoord> = tiles_in(to).collect();
        let tiles = coords.into_par_iter().filter_map(|coord| {
            let tile = coord.rect();
            let part = tile.intersect(to);
            let from = Whole::rect(part, |x, y| how.source(x, y));
            let mut data = self.read_rect(from);
            tidy(&mut data);
            if data.iter().all(|p| *p == self.fill) {
                return None;
            }
            let mut out = vec![self.fill; TILE_AREA];
            let along = if how.swap {
                how.step.0 * from.w
            } else {
                how.step.0
            };
            for y in part.y..part.bottom() {
                let (sx, sy) = how.source(part.x, y);
                let start = (sy - from.y) * from.w + sx - from.x;
                let row = ((y - tile.y) * TILE + part.x - tile.x) as usize;
                for (k, p) in (0..).zip(&mut out[row..row + part.w as usize]) {
                    *p = data[(start + along * k) as usize];
                }
            }
            Some((coord, Tile::new(out)))
        });
        Self {
            tiles: tiles.collect(),
            fill: self.fill,
            alpha_cache: OnceLock::new(),
        }
    }

    fn adopt_tiles(&mut self, other: Self) {
        self.alpha_cache = OnceLock::new();
        self.tiles.extend(other.tiles);
    }

    /// What lies in `bounds`, moved, on a plane of the same fill.
    pub fn turned(&self, how: Whole, bounds: IRect) -> Self {
        self.moved(how, bounds, |_| {})
    }

    /// A plane that is `value` in `rect` and `fill` elsewhere. The tiles that
    /// are all one value are one tile.
    pub fn filled(rect: IRect, value: P, fill: P) -> Self {
        let mut out = Self::new(fill);
        if value == fill {
            return out;
        }
        let whole = Tile::new(vec![value; TILE_AREA]);
        for coord in tiles_in(rect) {
            let part = coord.rect().intersect(rect);
            if part == coord.rect() {
                out.tiles.insert(coord, whole.clone());
            } else {
                out.write_rect(part, &vec![value; part.area()]);
            }
        }
        out
    }
}

/// See-through pixels keep no color.
fn clear<T: Copy + Default + PartialEq, const N: usize>(px: &mut [[T; N]]) {
    for p in px.iter_mut().filter(|p| p[3] == T::default()) {
        *p = [T::default(); N];
    }
}

impl Pixels {
    /// The tiles of two planes that hold different ones, together.
    pub fn beside(mut self, other: Self) -> Self {
        both!((&mut self, other), a, b => a.adopt_tiles(b), ());
        self
    }

    /// What lies in `bounds`, moved. See-through pixels lose their color.
    pub fn turned(&self, how: Whole, bounds: IRect) -> Self {
        let sheet = Sheet::default();
        match self {
            Self::U8(p) => Self::U8(p.moved(how, bounds, clear)),
            Self::U16(p) => Self::U16(p.moved(how, bounds, clear)),
            Self::F32(p) => Self::F32(p.moved(how, bounds, clear)),
            Self::C8(p, _) => Self::C8(p.moved(how, bounds, clear), sheet),
            Self::C16(p, _) => Self::C16(p.moved(how, bounds, clear), sheet),
            Self::S8(p) => Self::S8(p.turned(how, bounds)),
            Self::S16(p) => Self::S16(p.turned(how, bounds)),
        }
    }
}

#[cfg(test)]
#[path = "turn_tests.rs"]
mod tests;
