//! An adjustment made ready for many pixels.

use super::{Adjustment, color, lut, tone_table};
use crate::depth::Px;
use crate::space::Own;

/// An adjustment prepared for fast per-pixel use.
pub enum Mapper {
    Tables(Box<[lut::Table; 3]>),
    Function(color::Function),
}

impl Mapper {
    /// The adjusted colour; alpha passes through.
    pub fn map(&self, p: Px) -> Px {
        let [r, g, b] = match self {
            Self::Tables(t) => [
                lut::lookup(&t[0], p[0]),
                lut::lookup(&t[1], p[1]),
                lut::lookup(&t[2], p[2]),
            ],
            Self::Function(f) => f([p[0], p[1], p[2]]),
        };
        [r, g, b, p[3]]
    }
}

impl Adjustment {
    pub fn mapper(&self) -> Mapper {
        self.mapper_in(&Own::default())
    }

    /// The same as a picture does it: one of 8 bits in whole numbers, and a
    /// grayscale one by its own curve.
    pub fn mapper_in(&self, own: &Own) -> Mapper {
        if let Some(tables) = lut::tables(self, own.eight) {
            return Mapper::Tables(Box::new(tables));
        }
        if let Self::Posterize { levels } = *self
            && own.eight
        {
            let each = move |v| tone_table::posterized(levels, v);
            return Mapper::Function(Box::new(move |p| p.map(each)));
        }
        let gray = own.gray.as_ref();
        let gray = gray.and_then(|curve| color::gray_exposure(self, curve));
        Mapper::Function(gray.unwrap_or_else(|| color::function(self)))
    }
}
