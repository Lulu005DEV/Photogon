//! Sending tiles to the scratch disk. A tile can be in several places at once
//! (the picture, its history, a snapshot), and memory is free only when all of
//! them let go. So one round goes through every place that could hold a tile,
//! and puts the same resting tile wherever the same one was.

use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::scratch::{self, Scratch};
use super::{Pixels, Plane, Texel, Tile};

pub use super::page::in_memory;
pub use super::scratch::{close, in_use, lost_something, open};

/// Tiles that are in use and stay in memory.
#[derive(Default)]
pub struct Keep(HashSet<usize>);

pub struct Round<'a> {
    scratch: Arc<Scratch>,
    keep: &'a Keep,
    /// The tile that was, so that no other gets its key, and the one there is.
    moved: HashMap<usize, Box<dyn Any>>,
    /// Bytes still to be moved.
    left: usize,
    failed: bool,
    freed: usize,
}

impl Keep {
    pub fn plane<P: Texel>(&mut self, plane: &Plane<P>) {
        self.0.extend(plane.tiles.values().map(Tile::key));
    }

    pub fn pixels(&mut self, pixels: &Pixels) {
        super::pixels::each!(pixels, p => self.plane(p));
    }
}

impl<'a> Round<'a> {
    /// A round that moves about `bytes`; `None` without a scratch disk.
    pub fn new(keep: &'a Keep, bytes: usize) -> Option<Self> {
        Some(Self {
            scratch: scratch::current()?,
            keep,
            moved: HashMap::new(),
            left: bytes,
            failed: false,
            freed: 0,
        })
    }

    pub fn tile<P: Texel>(&mut self, tile: &mut Tile<P>) {
        let key = tile.key();
        if let Some((_, new)) = self
            .moved
            .get(&key)
            .and_then(|b| b.downcast_ref::<(Tile<P>, Tile<P>)>())
        {
            *tile = new.clone();
            return;
        }
        if self.left == 0 || !tile.is_in_memory() || self.keep.0.contains(&key) {
            return;
        }
        match tile.resting(&self.scratch) {
            Ok(new) => {
                let bytes = size_of_val::<[P]>(tile);
                self.left = self.left.saturating_sub(bytes);
                self.freed += bytes;
                let old = std::mem::replace(tile, new.clone());
                self.moved.insert(key, Box::new((old, new)));
            }
            Err(_) => (self.left, self.failed) = (0, true),
        }
    }

    pub fn plane<P: Texel>(&mut self, plane: &mut Plane<P>) {
        for tile in plane.tiles.values_mut() {
            self.tile(tile);
        }
    }

    pub fn pixels(&mut self, pixels: &mut Pixels) {
        super::pixels::each!(pixels, p => self.plane(p));
    }

    /// Bytes that went to the disk, or an error when it took no more.
    pub fn end(self) -> Result<usize, usize> {
        if self.failed {
            Err(self.freed)
        } else {
            Ok(self.freed)
        }
    }
}
