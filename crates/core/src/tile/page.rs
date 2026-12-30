//! One tile: its pixels are in memory or rest on the scratch disk. Whoever
//! reads them gets them, wherever they were.

use std::ops::Deref;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use super::scratch::{Place, Scratch};
use super::{TILE_AREA, Texel};

/// Bytes of all tiles in memory.
static IN_MEMORY: AtomicUsize = AtomicUsize::new(0);

/// Bytes that all tiles of the program hold in memory, each counted once.
pub fn in_memory() -> usize {
    IN_MEMORY.load(Ordering::Relaxed)
}

/// Pixels in memory, counted as long as they are there.
#[derive(Debug)]
struct Held<P: Texel>(Vec<P>);

impl<P: Texel> Held<P> {
    fn new(pixels: Vec<P>) -> Self {
        IN_MEMORY.fetch_add(size_of_val(pixels.as_slice()), Ordering::Relaxed);
        Self(pixels)
    }
}

impl<P: Texel> Drop for Held<P> {
    fn drop(&mut self) {
        IN_MEMORY.fetch_sub(size_of_val(self.0.as_slice()), Ordering::Relaxed);
    }
}

#[derive(Debug)]
struct Page<P: Texel> {
    /// Empty while the pixels are only on the scratch disk.
    held: OnceLock<Held<P>>,
    /// Where the same pixels are on the scratch disk.
    place: Option<Arc<Place>>,
}

impl<P: Texel> Page<P> {
    fn here(pixels: Vec<P>) -> Self {
        Self {
            held: OnceLock::from(Held::new(pixels)),
            place: None,
        }
    }

    fn pixels(&self) -> &Vec<P> {
        let held = self.held.get_or_init(|| {
            let read = self.place.as_ref().map(|p| p.read(TILE_AREA));
            Held::new(read.unwrap_or_else(|| vec![P::default(); TILE_AREA]))
        });
        &held.0
    }
}

impl<P: Texel> Clone for Page<P> {
    /// A copy to write to, so it has nothing to do with the scratch disk.
    fn clone(&self) -> Self {
        Self::here(self.pixels().clone())
    }
}

/// `TILE_AREA` pixels in row-major order. Clones share them until written.
#[derive(Clone, Debug)]
pub struct Tile<P: Texel>(Arc<Page<P>>);

impl<P: Texel> Tile<P> {
    pub fn new(pixels: Vec<P>) -> Self {
        Self(Arc::new(Page::here(pixels)))
    }

    /// True when both are one and the same.
    pub fn same_as(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// The pixels to write to, of this tile alone.
    pub fn pixels_mut(&mut self) -> &mut [P] {
        let page = Arc::make_mut(&mut self.0);
        page.pixels();
        // What is on the disk is about to be out of date.
        page.place = None;
        page.held
            .get_mut()
            .map_or(&mut [], |held| held.0.as_mut_slice())
    }

    /// What tells this tile from all others that exist.
    pub(super) fn key(&self) -> usize {
        Arc::as_ptr(&self.0) as usize
    }

    pub(super) fn is_in_memory(&self) -> bool {
        self.0.held.get().is_some()
    }

    /// The same tile, on the scratch disk only.
    pub(super) fn resting(&self, scratch: &Arc<Scratch>) -> std::io::Result<Self> {
        let place = match &self.0.place {
            Some(place) => place.clone(),
            None => Arc::new(scratch.write(self.0.pixels())?),
        };
        Ok(Self(Arc::new(Page {
            held: OnceLock::new(),
            place: Some(place),
        })))
    }
}

impl<P: Texel> Deref for Tile<P> {
    type Target = [P];

    fn deref(&self) -> &[P] {
        self.0.pixels()
    }
}
