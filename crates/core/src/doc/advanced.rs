//! Advanced blending options of a layer: fill opacity, Blend If, knockout and
//! which colour channels the layer touches.

use serde::{Deserialize, Serialize};

/// One Blend If slider pair: values 0..=255. Below `lo` the layer is hidden;
/// it fades in up to `lo_soft`, is fully shown up to `hi_soft`, and fades out
/// to nothing at `hi`. Splitting a slider (Alt-drag in Photoshop) makes
/// `lo < lo_soft` or `hi_soft < hi`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlendRange {
    pub lo: u8,
    pub lo_soft: u8,
    pub hi_soft: u8,
    pub hi: u8,
}

impl BlendRange {
    /// Shows everything.
    pub const FULL: Self = Self {
        lo: 0,
        lo_soft: 0,
        hi_soft: 255,
        hi: 255,
    };

    pub fn is_full(self) -> bool {
        self == Self::FULL
    }

    /// How much of a pixel with this value (0.0 to 1.0) shows, 0.0 to 1.0.
    pub fn weight(self, value: f32) -> f32 {
        let x = value.clamp(0.0, 1.0) * 255.0;
        let (lo, lo_soft) = (f32::from(self.lo), f32::from(self.lo_soft));
        let (hi_soft, hi) = (f32::from(self.hi_soft), f32::from(self.hi));
        let up = if lo_soft > lo {
            ((x - lo) / (lo_soft - lo)).clamp(0.0, 1.0)
        } else {
            f32::from(u8::from(x >= lo))
        };
        let down = if hi > hi_soft {
            ((hi - x) / (hi - hi_soft)).clamp(0.0, 1.0)
        } else {
            f32::from(u8::from(x <= hi))
        };
        up.min(down)
    }
}
fn is_full(r: &[BlendRange; 2]) -> bool {
    r.iter().all(|r| r.is_full())
}

fn full_pair() -> [BlendRange; 2] {
    [BlendRange::FULL; 2]
}

/// Blend If for this layer and for what lies under it. Index 0 is gray (the
/// brightness of the pixel), then red, green and blue. All four ranges apply
/// at once and their weights multiply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlendIf {
    pub this: [BlendRange; 4],
    pub under: [BlendRange; 4],
    /// The black of CMYK pictures, for this layer and for what lies under it.
    /// The other three are cyan, magenta and yellow there.
    #[serde(default = "full_pair", skip_serializing_if = "is_full")]
    pub black: [BlendRange; 2],
}

impl Default for BlendIf {
    fn default() -> Self {
        Self {
            this: [BlendRange::FULL; 4],
            under: [BlendRange::FULL; 4],
            black: full_pair(),
        }
    }
}

fn product(ranges: &[BlendRange; 4], black: BlendRange, c: [f32; 5]) -> f32 {
    ranges
        .iter()
        .chain([&black])
        .zip(c)
        .filter(|(r, _)| !r.is_full())
        .map(|(r, v)| r.weight(v))
        .product()
}

impl BlendIf {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// How much of a layer pixel of colour `this` shows over backdrop colour
    /// `under`: brightness, the three color values, and black in CMYK pictures. A transparent backdrop (`None`) has no colour to test, so the
    /// "underlying" ranges are skipped there.
    pub fn weight(&self, this: [f32; 5], under: Option<[f32; 5]>) -> f32 {
        let own = product(&self.this, self.black[0], this);
        under.map_or(own, |u| own * product(&self.under, self.black[1], u))
    }
}

/// What a layer cuts through when its fill is less than full.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Knockout {
    #[default]
    None,
    /// Down to what lay under the group the layer is in.
    Shallow,
    /// Down to transparency.
    Deep,
}

fn one() -> f32 {
    1.0
}

fn all_channels() -> [bool; 3] {
    [true; 3]
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Advanced {
    /// Opacity of the layer's own pixels only, 0.0 to 1.0. Layer effects keep
    /// the layer opacity.
    #[serde(default = "one")]
    pub fill: f32,
    #[serde(default)]
    pub blend_if: BlendIf,
    #[serde(default)]
    pub knockout: Knockout,
    /// Red, green and blue: false leaves that channel of the backdrop alone.
    #[serde(default = "all_channels")]
    pub channels: [bool; 3],
    /// The same for the black of CMYK pictures.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub black: bool,
    /// Overlays, inner glow, inner shadow and satin blend with the layer as
    /// one, by its blend mode and fill opacity. Otherwise each blends on top
    /// of it by its own mode.
    #[serde(default)]
    pub interior_group: bool,
    /// Layers clipped to this one blend with it as one. Otherwise each blends
    /// with the picture by its own mode.
    #[serde(default = "yes")]
    pub clipped_group: bool,
    /// Effects and knockout follow the layer's transparency. Otherwise they
    /// fill the whole layer.
    #[serde(default = "yes")]
    pub transparency_shapes: bool,
    /// The layer mask hides the effects instead of shaping them.
    #[serde(default)]
    pub mask_hides: bool,
    /// The same for the vector mask.
    #[serde(default)]
    pub vector_mask_hides: bool,
}

fn yes() -> bool {
    true
}

fn is_yes(v: &bool) -> bool {
    *v
}

impl Default for Advanced {
    fn default() -> Self {
        Self {
            fill: 1.0,
            blend_if: BlendIf::default(),
            knockout: Knockout::None,
            channels: [true; 3],
            black: true,
            interior_group: false,
            clipped_group: true,
            transparency_shapes: true,
            mask_hides: false,
            vector_mask_hides: false,
        }
    }
}

impl Advanced {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Whether the layer changes channel `n` of the picture.
    pub fn touches(&self, n: usize) -> bool {
        self.channels.get(n).copied().unwrap_or(self.black)
    }

    pub fn touches_all(&self) -> bool {
        self.channels == [true; 3] && self.black
    }
}

#[cfg(test)]
#[path = "advanced_tests.rs"]
mod tests;
