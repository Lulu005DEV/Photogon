//! Bulk rectangle access, copying row slices tile by tile.

use rayon::prelude::*;

use super::{Plane, TILE, TILE_AREA, Texel, Tile, TileCoord, tiles_in};
use crate::geom::IRect;

/// From this many pixels on the work is shared out to all processors.
const MANY: usize = 8 * TILE_AREA;

/// The rows that a tile and a buffer over `rect` have in common: where each
/// begins in the buffer and in the tile, and how long it is.
fn rows(coord: TileCoord, rect: IRect) -> impl Iterator<Item = (usize, usize, usize)> {
    let tile = coord.rect();
    let part = tile.intersect(rect);
    (part.y..part.bottom()).map(move |y| {
        let src = ((y - rect.y) * rect.w + part.x - rect.x) as usize;
        let dst = ((y - tile.y) * TILE + part.x - tile.x) as usize;
        (src, dst, part.w as usize)
    })
}

/// Puts what `data` over `rect` has of a tile into it.
fn lay<P: Texel>(coord: TileCoord, rect: IRect, data: &[P], tile: &mut [P]) {
    for (src, dst, len) in rows(coord, rect) {
        tile[dst..dst + len].copy_from_slice(&data[src..src + len]);
    }
}

impl<P: Texel> Plane<P> {
    /// Copies `rect` into a row-major buffer of `rect.area()` pixels.
    pub fn read_rect(&self, rect: IRect) -> Vec<P> {
        let mut out = vec![self.fill; rect.area()];
        if rect.is_empty() {
            return out;
        }
        // Each piece is what one row of tiles has of it.
        let wide = rect.w as usize;
        let first = (TILE - rect.y.rem_euclid(TILE)).min(rect.h);
        let (top, rest) = out.split_at_mut(first as usize * wide);
        let below = rest.chunks_mut(TILE as usize * wide);
        let mut y = rect.y;
        let mut pieces: Vec<(IRect, &mut [P])> = Vec::new();
        for piece in std::iter::once(top).chain(below) {
            let h = (piece.len() / wide) as i32;
            pieces.push((IRect::new(rect.x, y, rect.w, h), piece));
            y += h;
        }
        if rect.area() < MANY {
            pieces
                .into_iter()
                .for_each(|(r, piece)| self.copy(r, piece));
        } else {
            let pieces = pieces.into_par_iter();
            pieces.for_each(|(r, piece)| self.copy(r, piece));
        }
        out
    }

    /// Copies what the tiles hold of `rect` into `out`.
    fn copy(&self, rect: IRect, out: &mut [P]) {
        for coord in tiles_in(rect) {
            let Some(tile) = self.tile(coord) else {
                continue;
            };
            for (there, here, len) in rows(coord, rect) {
                out[there..there + len].copy_from_slice(&tile[here..here + len]);
            }
        }
    }

    /// Writes a row-major buffer covering `rect`. Tiles that would stay equal
    /// are left untouched so that undo and redraw see no change.
    pub fn write_rect(&mut self, rect: IRect, data: &[P]) {
        if data.len() != rect.area() {
            return;
        }
        if data.len() < MANY {
            for coord in tiles_in(rect) {
                if self.changes(coord, rect, data) {
                    lay(coord, rect, data, self.tile_mut(coord));
                }
            }
            return;
        }
        let coords: Vec<TileCoord> = tiles_in(rect).collect();
        let made: Vec<(TileCoord, Tile<P>)> = coords
            .into_par_iter()
            .filter(|c| self.changes(*c, rect, data))
            .map(|c| {
                let old = self.tile(c).map(|t| t.to_vec());
                let mut tile = old.unwrap_or_else(|| vec![self.fill; TILE_AREA]);
                lay(c, rect, data, &mut tile);
                (c, Tile::new(tile))
            })
            .collect();
        for (coord, tile) in made {
            self.put_tile(coord, Some(tile));
        }
    }

    /// Whether `data` over `rect` differs from what the tile holds.
    fn changes(&self, coord: TileCoord, rect: IRect, data: &[P]) -> bool {
        let tile = self.tile(coord);
        rows(coord, rect).any(|(src, dst, len)| match tile {
            Some(t) => t[dst..dst + len] != data[src..src + len],
            None => data[src..src + len].iter().any(|p| *p != self.fill),
        })
    }

    /// Discards everything outside `keep`.
    pub fn trim(&mut self, keep: IRect) {
        let coords: Vec<_> = self.coords().collect();
        let fill = self.fill;
        for coord in coords {
            let tile = coord.rect();
            let inside = tile.intersect(keep);
            if inside.is_empty() {
                self.put_tile(coord, None);
            } else if inside != tile {
                // Rewrites only the parts of the tile with something to drop.
                self.update_rect(tile, |x, y, p| if inside.contains(x, y) { p } else { fill });
            }
        }
    }

    /// A plane holding `data` with its top-left corner at `rect.x, rect.y`.
    pub fn from_rect(rect: IRect, data: &[P], fill: P) -> Self {
        let mut plane = Self::new(fill);
        plane.write_rect(rect, data);
        plane
    }

    /// Applies `f` to every pixel in `rect`, writing back only changed tiles.
    pub fn update_rect(&mut self, rect: IRect, mut f: impl FnMut(i32, i32, P) -> P) {
        if rect.is_empty() {
            return;
        }
        let mut data = self.read_rect(rect);
        for (i, px) in data.iter_mut().enumerate() {
            let x = rect.x + (i % rect.w as usize) as i32;
            let y = rect.y + (i / rect.w as usize) as i32;
            *px = f(x, y, *px);
        }
        self.write_rect(rect, &data);
    }
}
