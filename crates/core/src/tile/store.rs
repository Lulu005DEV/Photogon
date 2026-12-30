//! How a layer's pixels are held: bits per channel, and which channels.

use crate::depth::{Depth, Px, Sample};

/// The channels stored for each pixel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Make {
    /// Three color values and coverage.
    #[default]
    Colors,
    /// Cyan, magenta, yellow, coverage and black.
    Inks,
    /// One value, always opaque: a channel of a Multichannel picture.
    Sheet,
}

/// What a layer of some picture is stored as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Store {
    pub depth: Depth,
    pub make: Make,
}

impl Store {
    /// Bytes of one stored pixel.
    pub fn bytes_per_pixel(self) -> usize {
        let channels = match self.make {
            Make::Colors => 4,
            Make::Inks => 5,
            Make::Sheet => 1,
        };
        self.depth.bits() as usize / 8 * channels
    }
}

impl From<Depth> for Store {
    fn from(depth: Depth) -> Self {
        Self {
            depth,
            make: Make::Colors,
        }
    }
}

/// One value stands for all; whatever is see-through shows white paper.
macro_rules! sheet_sample {
    ($t:ty, $max:expr, $depth:expr) => {
        impl Sample for $t {
            const DEPTH: Depth = $depth;

            #[inline]
            fn to_px(self) -> Px {
                let v = f32::from(self) / $max;
                [v, v, v, 1.0]
            }

            #[inline]
            fn from_px([v, _, _, a]: Px) -> Self {
                let laid = v * a + 1.0 - a;
                (laid.clamp(0.0, 1.0) * $max + 0.5) as $t
            }
        }
    };
}

sheet_sample!(u8, 255.0, Depth::Eight);
sheet_sample!(u16, 65535.0, Depth::Sixteen);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_is_opaque_and_starts_as_paper() {
        assert_eq!(51u8.to_px(), [0.2, 0.2, 0.2, 1.0]);
        assert_eq!(u8::from_px([0.0, 0.0, 0.0, 0.5]), 128);
        assert_eq!(u16::from_px([0.3, 0.9, 0.9, 0.0]), 65535);
    }
}
