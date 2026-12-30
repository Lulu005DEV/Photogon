//! The tiles of a document, for the scratch disk.

use super::{Document, Layer};
use crate::tile::rest::{Keep, Round};

impl Layer {
    pub(crate) fn rest(&mut self, round: &mut Round) {
        round.pixels(&mut self.pixels);
        self.mask.iter_mut().for_each(|m| round.plane(m));
    }
}

impl Document {
    /// Sends what fits into the round to the scratch disk. The document stays
    /// as it is: whoever reads a tile gets it back.
    pub fn rest(&mut self, round: &mut Round) {
        self.layers.values_mut().for_each(|l| l.rest(round));
        self.selection.iter_mut().for_each(|s| round.plane(s));
        let channels = self.channels.iter_mut();
        channels.for_each(|c| round.plane(&mut c.plane));
    }

    /// Notes all tiles of this document, so that they stay in memory.
    pub fn keep(&self, keep: &mut Keep) {
        for layer in self.layers.values() {
            keep.pixels(&layer.pixels);
            layer.mask.iter().for_each(|m| keep.plane(m));
        }
        self.selection.iter().for_each(|s| keep.plane(s));
        self.channels.iter().for_each(|c| keep.plane(&c.plane));
    }
}
