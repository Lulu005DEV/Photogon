//! Changed tiles of one plane.

use crate::tile::rest::Round;
use crate::tile::{Plane, Texel, Tile, TileCoord};

/// For each changed tile, `[before, after]`.
pub(super) struct PlaneDelta<P: Texel> {
    fill: [P; 2],
    tiles: Vec<(TileCoord, [Option<Tile<P>>; 2])>,
}

/// Whether two versions of a tile hold the same, though each was written on
/// its own.
fn equal<P: Texel>(fill: P, [a, b]: &[Option<Tile<P>>; 2]) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a[..] == b[..],
        (Some(t), None) | (None, Some(t)) => t.iter().all(|p| *p == fill),
        (None, None) => true,
    }
}

impl<P: Texel> PlaneDelta<P> {
    pub fn between(before: &Plane<P>, after: &Plane<P>) -> Self {
        let alike = before.fill() == after.fill();
        let tiles = before
            .changed_tiles(after)
            .into_iter()
            .map(|c| (c, [before.tile(c).cloned(), after.tile(c).cloned()]))
            .filter(|(_, both)| !alike || !equal(before.fill(), both))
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
