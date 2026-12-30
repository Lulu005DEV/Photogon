//! Bulk rectangle access, copying row slices tile by tile.

use super::{Plane, TILE, Texel, tiles_in};
use crate::geom::IRect;

impl<P: Texel> Plane<P> {
    /// Copies `rect` into a row-major buffer of `rect.area()` pixels.
    pub fn read_rect(&self, rect: IRect) -> Vec<P> {
        let mut out = vec![self.fill; rect.area()];
        for coord in tiles_in(rect) {
            let Some(tile) = self.tile(coord) else {
                continue;
            };
            let tr = coord.rect();
            let part = tr.intersect(rect);
            let len = part.w as usize;
            for y in part.y..part.bottom() {
                let src = ((y - tr.y) * TILE + part.x - tr.x) as usize;
                let dst = ((y - rect.y) * rect.w + part.x - rect.x) as usize;
                out[dst..dst + len].copy_from_slice(&tile[src..src + len]);
            }
        }
        out
    }

    /// Writes a row-major buffer covering `rect`. Tiles that would stay equal
    /// are left untouched so that undo and redraw see no change.
    pub fn write_rect(&mut self, rect: IRect, data: &[P]) {
        if data.len() != rect.area() {
            return;
        }
        let fill = self.fill;
        for coord in tiles_in(rect) {
            let tr = coord.rect();
            let part = tr.intersect(rect);
            let len = part.w as usize;
            let row = |y: i32| {
                let src = ((y - rect.y) * rect.w + part.x - rect.x) as usize;
                let dst = ((y - tr.y) * TILE + part.x - tr.x) as usize;
                (src, dst)
            };
            let unchanged = (part.y..part.bottom()).all(|y| {
                let (src, dst) = row(y);
                match self.tile(coord) {
                    Some(t) => t[dst..dst + len] == data[src..src + len],
                    None => data[src..src + len].iter().all(|p| *p == fill),
                }
            });
            if unchanged {
                continue;
            }
            let tile = self.tile_mut(coord);
            for y in part.y..part.bottom() {
                let (src, dst) = row(y);
                tile[dst..dst + len].copy_from_slice(&data[src..src + len]);
            }
        }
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
