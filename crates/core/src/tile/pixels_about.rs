//! What is in a layer's tiles: where, how much, and whether it differs.

use super::ink::InkSample;
use super::pixels::{Pixels, both, each, seen};
use super::store::{Make, Store};
use super::{Tile, TileCoord};
use crate::depth::{Depth, Sample};
use crate::geom::IRect;

impl Pixels {
    /// Tight bounds of pixels with non-zero alpha.
    pub fn alpha_bounds(&self) -> IRect {
        seen!(
            self,
            p => p.cached_alpha_bounds(|v| v.to_px()[3] != 0.0),
            _s => p.cached_alpha_bounds(|v| v.to_ink()[3] != 0.0)
        )
    }

    pub fn tile_bounds(&self) -> IRect {
        each!(self, p => p.tile_bounds())
    }

    pub fn tile_count(&self) -> usize {
        each!(self, p => p.tile_count())
    }

    pub fn coords(&self) -> Vec<TileCoord> {
        each!(self, p => p.coords().collect())
    }

    /// Discards everything outside `keep`.
    pub fn trim(&mut self, keep: IRect) {
        each!(self, p => p.trim(keep));
    }

    /// Drops tiles that hold only the fill value.
    pub fn prune(&mut self) {
        each!(self, p => p.prune());
    }

    /// Bytes held by stored tiles.
    pub fn stored_bytes(&self) -> usize {
        self.tile_count() * super::TILE_AREA * self.store().bytes_per_pixel()
    }

    /// True when both hold exactly the same tiles.
    pub fn same_as(&self, other: &Self) -> bool {
        both!((self, other), a, b => a.same_as(b), false)
    }

    /// Coordinates whose tiles differ. Different kinds differ everywhere.
    pub fn changed_tiles(&self, other: &Self) -> Vec<TileCoord> {
        both!((self, other), a, b => a.changed_tiles(b), {
            let mut all = self.coords();
            for c in other.coords() {
                if !all.contains(&c) {
                    all.push(c);
                }
            }
            all
        })
    }

    /// Which part of a tile differs; all of it where the kinds differ.
    pub fn changed_within(&self, other: &Self, coord: TileCoord) -> IRect {
        both!((self, other), a, b => a.changed_within(b, coord), coord.rect())
    }

    /// The same numbers stored at another depth (rounded, or clamped to 0..1
    /// when the target is an integer depth).
    pub fn convert(&self, depth: Depth) -> Pixels {
        if self.depth() == depth {
            return self.clone();
        }
        let store = Store {
            depth,
            make: self.store().make,
        };
        let mut out = Pixels::new(store);
        for coord in self.coords() {
            let rect = coord.rect();
            if store.make == Make::Inks {
                out.write_inks(rect, &self.read_inks(rect));
            } else {
                out.write_rect(rect, &self.read_rect(rect));
            }
        }
        out
    }

    /// One 8-bit tile for display, if the tile exists.
    pub fn tile_u8(&self, coord: TileCoord) -> Option<Tile<[u8; 4]>> {
        match self {
            Pixels::U8(p) => p.tile(coord).cloned(),
            _ => {
                let rect = coord.rect();
                self.coords()
                    .contains(&coord)
                    .then(|| Pixels::from_rect(Depth::Eight, rect, &self.read_rect(rect)))
                    .and_then(|p| match p {
                        Pixels::U8(plane) => plane.tile(coord).cloned(),
                        _ => None,
                    })
            }
        }
    }
}
