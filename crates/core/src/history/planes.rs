//! Changed tiles of one plane.

use crate::tile::rest::Round;
use crate::tile::{Plane, Texel, Tile, TileCoord};

/// For each changed tile, `[before, after]`.
pub(super) struct PlaneDelta<P: Texel> {
    fill: [P; 2],
    tiles: Vec<(TileCoord, [Option<Tile<P>>; 2])>,
}

impl<P: Texel> PlaneDelta<P> {
    pub fn between(before: &Plane<P>, after: &Plane<P>) -> Self {
        let tiles = before
            .changed_tiles(after)
            .into_iter()
            .map(|c| (c, [before.tile(c).cloned(), after.tile(c).cloned()]))
            .collect();
        Self {
            fill: [before.fill(), after.fill()],
            tiles,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty() && self.fill[0] == self.fill[1]
    }

    pub fn apply(&self, plane: &mut Plane<P>, side: usize) {
        plane.set_fill(self.fill[side]);
        for (coord, versions) in &self.tiles {
            plane.put_tile(*coord, versions[side].clone());
        }
    }

    /// Sends what fits into the round to the scratch disk.
    pub fn rest(&mut self, round: &mut Round) {
        let versions = self.tiles.iter_mut().flat_map(|(_, v)| v);
        versions.flatten().for_each(|t| round.tile(t));
    }

    pub fn stored_tiles(&self) -> usize {
        self.tiles
            .iter()
            .map(|(_, v)| v.iter().flatten().count())
            .sum()
    }
}
