//! `Plane`: one channel group of a layer, mask or selection.

use std::collections::HashMap;
use std::sync::OnceLock;

use bytemuck::Pod;

use super::{TILE, TILE_AREA, Tile, TileCoord};
use crate::geom::IRect;

/// A value that can be stored per pixel. It is made of plain numbers, so it
/// can be written to the scratch disk as it is.
pub trait Texel: Copy + PartialEq + Default + Send + Sync + Pod {}
impl<T: Copy + PartialEq + Default + Send + Sync + Pod> Texel for T {}

/// An unbounded image. Missing tiles read as `fill`. Cloning is cheap because
/// tiles are shared until written.
#[derive(Clone, Debug)]
pub struct Plane<P: Texel> {
    pub(super) tiles: HashMap<TileCoord, Tile<P>>,
    pub(super) fill: P,
    /// Tight bounds of visible pixels, worked out on first use and dropped by
    /// every write. Layer effects ask for it once per rendered tile.
    pub(super) alpha_cache: OnceLock<IRect>,
}

impl<P: Texel> Default for Plane<P> {
    fn default() -> Self {
        Self::new(P::default())
    }
}

impl<P: Texel> Plane<P> {
    pub fn new(fill: P) -> Self {
        Self {
            tiles: HashMap::new(),
            fill,
            alpha_cache: OnceLock::new(),
        }
    }

    pub fn fill(&self) -> P {
        self.fill
    }

    /// Changes the value that missing tiles read as.
    pub fn set_fill(&mut self, fill: P) {
        self.alpha_cache = OnceLock::new();
        self.fill = fill;
    }

    pub fn get(&self, x: i32, y: i32) -> P {
        let coord = TileCoord::of(x, y);
        match self.tiles.get(&coord) {
            Some(tile) => tile[Self::index(x, y)],
            None => self.fill,
        }
    }

    pub fn set(&mut self, x: i32, y: i32, value: P) {
        let coord = TileCoord::of(x, y);
        let index = Self::index(x, y);
        self.tile_mut(coord)[index] = value;
    }

    fn index(x: i32, y: i32) -> usize {
        (y.rem_euclid(TILE) * TILE + x.rem_euclid(TILE)) as usize
    }

    pub fn tile(&self, coord: TileCoord) -> Option<&Tile<P>> {
        self.tiles.get(&coord)
    }

    /// Writable pixels of a tile, creating or un-sharing it as needed.
    pub fn tile_mut(&mut self, coord: TileCoord) -> &mut [P] {
        self.alpha_cache = OnceLock::new();
        let fill = self.fill;
        let tile = self
            .tiles
            .entry(coord)
            .or_insert_with(|| Tile::new(vec![fill; TILE_AREA]));
        tile.pixels_mut()
    }

    /// Replaces or removes a whole tile (used by undo and file loading).
    pub fn put_tile(&mut self, coord: TileCoord, tile: Option<Tile<P>>) {
        self.alpha_cache = OnceLock::new();
        match tile {
            Some(t) if t.len() == TILE_AREA => {
                self.tiles.insert(coord, t);
            }
            _ => {
                self.tiles.remove(&coord);
            }
        }
    }

    pub fn coords(&self) -> impl Iterator<Item = TileCoord> + '_ {
        self.tiles.keys().copied()
    }

    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }

    /// Drops tiles that hold nothing but the fill value.
    pub fn prune(&mut self) {
        self.alpha_cache = OnceLock::new();
        let fill = self.fill;
        self.tiles.retain(|_, t| t.iter().any(|p| *p != fill));
    }

    /// True when both planes share exactly the same tiles and fill.
    pub fn same_as(&self, other: &Self) -> bool {
        self.fill == other.fill
            && self.tiles.len() == other.tiles.len()
            && self
                .tiles
                .iter()
                .all(|(c, t)| other.tiles.get(c).is_some_and(|o| t.same_as(o)))
    }

    /// The smallest rectangle of a tile that holds all that differs between
    /// two planes there, in the planes' own space.
    pub fn changed_within(&self, other: &Self, coord: TileCoord) -> IRect {
        let whole = coord.rect();
        let (a, b) = (self.tiles.get(&coord), other.tiles.get(&coord));
        let wide = TILE as usize;
        let empty = vec![self.fill; wide];
        let row = |t: Option<&'_ Tile<P>>, y: usize, x: usize| -> P {
            t.map_or(empty[x], |t| t[y * wide + x])
        };
        if self.fill != other.fill {
            return whole;
        }
        let differs = |y: usize| -> bool {
            let line = |t: Option<&Tile<P>>| t.map(|t| t[y * wide..(y + 1) * wide].to_vec());
            match (a, b) {
                (Some(a), Some(b)) => a[y * wide..(y + 1) * wide] != b[y * wide..(y + 1) * wide],
                (one, two) => line(one.or(two)).is_some_and(|l| l != empty),
            }
        };
        let Some(top) = (0..wide).find(|y| differs(*y)) else {
            return IRect::EMPTY;
        };
        let bottom = (top..wide).rfind(|y| differs(*y)).unwrap_or(top);
        let (mut left, mut right) = (wide, 0);
        for y in top..=bottom {
            let other = |x: &usize| row(a, y, *x) != row(b, y, *x);
            // Only what is outside of what is known already needs a look.
            if let Some(x) = (0..left).find(other) {
                left = x;
            }
            if let Some(x) = (right.max(left)..wide).rfind(other) {
                right = right.max(x);
            }
        }
        IRect::new(
            whole.x + left as i32,
            whole.y + top as i32,
            (right.max(left) - left + 1) as i32,
            (bottom - top + 1) as i32,
        )
    }

    /// Coordinates whose tiles differ (by identity) between two planes.
    pub fn changed_tiles(&self, other: &Self) -> Vec<TileCoord> {
        let mut out: Vec<TileCoord> = self
            .tiles
            .iter()
            .filter(|(c, t)| other.tiles.get(c).is_none_or(|o| !t.same_as(o)))
            .map(|(c, _)| *c)
            .collect();
        out.extend(other.coords().filter(|c| !self.tiles.contains_key(c)));
        out
    }
}
