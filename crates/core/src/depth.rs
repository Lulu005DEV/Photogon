//! Bit depth: how many bits one colour channel has, and the working pixel that
//! every tool, filter and the compositor exchange with the storage.
//!
//! Storage is depth-specific (see `tile::Pixels`), but code that edits pixels
//! reads and writes `Px` blocks: four `f32` values, straight alpha, nominally
//! 0..1. Only 32-bit documents may hold values outside that range.

use serde::{Deserialize, Serialize};

/// One working pixel: red, green, blue and alpha.
pub type Px = [f32; 4];

/// The pixel laid on white: opaque, with each colour mixed by its alpha.
pub fn over_white(p: Px) -> Px {
    let [r, g, b] = [0, 1, 2].map(|i| p[i] * p[3] + 1.0 - p[3]);
    [r, g, b, 1.0]
}

/// Bits per channel of a document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Depth {
    #[default]
    #[serde(rename = "8")]
    Eight,
    #[serde(rename = "16")]
    Sixteen,
    /// 32-bit floating point (HDR). Values above 1.0 are kept.
    #[serde(rename = "32")]
    Float,
}

impl Depth {
    pub const ALL: [Depth; 3] = [Depth::Eight, Depth::Sixteen, Depth::Float];

    pub fn bits(self) -> u32 {
        match self {
            Depth::Eight => 8,
            Depth::Sixteen => 16,
            Depth::Float => 32,
        }
    }

    /// Bytes of one stored RGBA pixel.
    pub fn bytes_per_pixel(self) -> usize {
        self.bits() as usize / 8 * 4
    }

    pub fn label(self) -> &'static str {
        match self {
            Depth::Eight => "8 bits/channel",
            Depth::Sixteen => "16 bits/channel",
            Depth::Float => "32 bits/channel (HDR)",
        }
    }

    pub fn from_bits(bits: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.bits() == bits)
    }
}

/// A stored pixel type that converts to and from the working pixel.
pub trait Sample: Copy + PartialEq + Default + Send + Sync + 'static {
    const DEPTH: Depth;
    fn to_px(self) -> Px;
    /// Rounds to the nearest stored value; integer depths clamp to 0..1.
    fn from_px(px: Px) -> Self;
}

impl Sample for [u8; 4] {
    const DEPTH: Depth = Depth::Eight;

    // Written out: this is where most of the time of drawing goes, and
    // `map` over an array is several times slower.
    #[inline]
    fn to_px(self) -> Px {
        let [r, g, b, a] = self;
        let one = |v: u8| f32::from(v) / 255.0;
        [one(r), one(g), one(b), one(a)]
    }

    #[inline]
    fn from_px([r, g, b, a]: Px) -> Self {
        let one = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let out = [one(r), one(g), one(b), one(a)];
        // Fully transparent pixels all look alike, so they are stored alike.
        if out[3] == 0 { [0; 4] } else { out }
    }
}

impl Sample for [u16; 4] {
    const DEPTH: Depth = Depth::Sixteen;

    #[inline]
    fn to_px(self) -> Px {
        let [r, g, b, a] = self;
        let one = |v: u16| f32::from(v) / 65535.0;
        [one(r), one(g), one(b), one(a)]
    }

    #[inline]
    fn from_px([r, g, b, a]: Px) -> Self {
        let one = |v: f32| (v.clamp(0.0, 1.0) * 65535.0 + 0.5) as u16;
        let out = [one(r), one(g), one(b), one(a)];
        if out[3] == 0 { [0; 4] } else { out }
    }
}

impl Sample for [f32; 4] {
    const DEPTH: Depth = Depth::Float;

    fn to_px(self) -> Px {
        self
    }

    fn from_px(px: Px) -> Self {
        // NaN would poison every blend that follows.
        px.map(|v| if v.is_nan() { 0.0 } else { v })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_bit_values_survive_a_round_trip_exactly() {
        for v in 1..=255u8 {
            let px = [v, 255 - v, v / 2, v];
            assert_eq!(<[u8; 4]>::from_px(px.to_px()), px);
        }
    }

    #[test]
    fn sixteen_bit_values_survive_a_round_trip_exactly() {
        for v in (1..=65535u32).step_by(7) {
            let v = v as u16;
            let px = [v, 65535 - v, v / 3, 65535];
            assert_eq!(<[u16; 4]>::from_px(px.to_px()), px);
        }
        assert_eq!(<[u16; 4]>::from_px([1.0; 4]), [65535; 4]);
    }

    #[test]
    fn integer_depths_clamp_and_float_keeps_hdr_values() {
        assert_eq!(
            <[u8; 4]>::from_px([-1.0, 2.0, 0.5, 1.0]),
            [0, 255, 128, 255]
        );
        assert_eq!(
            <[f32; 4]>::from_px([4.5, -0.25, 0.5, 1.0]),
            [4.5, -0.25, 0.5, 1.0]
        );
        assert_eq!(<[f32; 4]>::from_px([f32::NAN, 1.0, 0.0, 1.0])[0], 0.0);
    }

    #[test]
    fn depths_know_their_size() {
        assert_eq!(Depth::Eight.bytes_per_pixel(), 4);
        assert_eq!(Depth::Sixteen.bytes_per_pixel(), 8);
        assert_eq!(Depth::Float.bytes_per_pixel(), 16);
        assert_eq!(Depth::from_bits(16), Some(Depth::Sixteen));
        assert_eq!(Depth::from_bits(12), None);
    }
}
