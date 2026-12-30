//! Filling a hole in a picture so that lines and surfaces go on, by LaMa.

use std::path::Path;

use crate::runner::{Block, Runner};
use crate::{Error, Map, Picture, Result, lama};

/// The model works on a square of this many pixels.
pub const SIDE: usize = 512;

#[derive(Debug)]
pub struct Filler(Runner);

impl Filler {
    pub fn open(path: &Path) -> Result<Self> {
        let network = lama::network(path, SIDE)?;
        Runner::new(network, &[&[1, 3, SIDE, SIDE], &[1, 1, SIDE, SIDE]]).map(Self)
    }

    /// Fills where `hole` is more than half. Both are `SIDE` pixels wide and
    /// high.
    pub fn square(&self, picture: &Picture, hole: &Map) -> Result<Picture> {
        let mask = hole.data.iter().map(|v| f32::from(*v > 0.5)).collect();
        let input = vec![
            Block::new(
                &[1, 3, SIDE, SIDE],
                picture.planes(|v, _| v.clamp(0.0, 1.0)),
            ),
            Block::new(&[1, 1, SIDE, SIDE], mask),
        ];
        let out = self.0.run(input)?;
        let out = out.into_iter().next().ok_or(Error::Damaged)?.data;
        let size = SIDE * SIDE;
        if out.len() != 3 * size {
            return Err(Error::Damaged);
        }
        Ok(Picture {
            w: SIDE,
            h: SIDE,
            rgb: (0..size)
                .map(|i| [out[i], out[size + i], out[2 * size + i]])
                .collect(),
        })
    }
}
