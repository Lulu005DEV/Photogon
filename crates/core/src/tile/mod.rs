//! Sparse tiled pixel storage with copy-on-write tiles.

mod bounds;
mod ink;
mod page;
mod pixels;
mod pixels_about;
mod plane;
mod region;
pub mod rest;
mod scratch;
mod store;
mod turn;

pub use ink::{InkPx, InkSample, Sheet};
pub use page::Tile;
pub use pixels::Pixels;
pub use plane::{Plane, Texel};
pub use store::{Make, Store};
pub use turn::Whole;

use crate::geom::IRect;

/// Tile edge length in pixels.
pub const TILE: i32 = 256;
/// Pixels in one tile.
pub const TILE_AREA: usize = (TILE * TILE) as usize;

/// Position of a tile in the tile grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileCoord {
    pub x: i32,
    pub y: i32,
}

impl TileCoord {
    pub fn of(x: i32, y: i32) -> Self {
        Self {
            x: x.div_euclid(TILE),
            y: y.div_euclid(TILE),
        }
    }

    pub fn rect(self) -> IRect {
        IRect::new(self.x * TILE, self.y * TILE, TILE, TILE)
    }
}

/// Every tile that overlaps `rect`, row by row.
pub fn tiles_in(rect: IRect) -> impl Iterator<Item = TileCoord> {
    let (first, last) = if rect.is_empty() {
        (TileCoord { x: 0, y: 0 }, TileCoord { x: -1, y: -1 })
    } else {
        (
            TileCoord::of(rect.x, rect.y),
            TileCoord::of(rect.right() - 1, rect.bottom() - 1),
        )
    };
    (first.y..=last.y).flat_map(move |y| (first.x..=last.x).map(move |x| TileCoord { x, y }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_cover_negative_space() {
        assert_eq!(TileCoord::of(-1, 0), TileCoord { x: -1, y: 0 });
        let tiles: Vec<_> = tiles_in(IRect::new(-1, -1, 2, 2)).collect();
        assert_eq!(tiles.len(), 4);
        assert_eq!(tiles_in(IRect::EMPTY).count(), 0);
    }
}
