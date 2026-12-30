//! Tonal and colour adjustments. The same values drive the destructive
//! Image menu commands and adjustment layers.

mod apply;
mod around;
mod auto;
pub mod auto_options;
pub mod balance;
pub mod bright;
mod channels;
mod color;
mod curve;
pub mod curve_drawn;
pub mod dropper;
mod histogram;
mod histogram_stats;
pub mod hue_limits;
pub mod hue_sat;
mod light;
mod looks;
mod lookup;
pub mod lookup_out;
pub(crate) mod lut;
mod mapper;
mod matching;
pub(crate) mod mixers;
pub mod on_image;
mod presets;
mod presets_color;
mod ranges;
mod replace;
mod tone_table;
mod vibrance;

pub use apply::apply_to_layer;
pub use around::{ClarityDehaze, Grain};
pub use auto::{auto_color, auto_contrast, auto_tone, equalize};
pub(crate) use bright::line as legacy_line;
pub(crate) use curve::natural;
pub use curve::{spline, spline_fn};
pub use histogram::{Histogram, histogram};
pub use histogram_stats::{HistogramStats, histogram_stats, percentile};
pub use light::{ColorVibrance, Light};
pub use looks::{Look, looks};
pub use lookup::{Lookup, LookupKind, Table3d};
pub use mapper::Mapper;
pub use matching::{Matched, Stats, stats_of};
pub(crate) use mixers::families;
pub use presets::{CURVES_PRESETS, LEVELS_PRESETS, curves_preset, levels_preset};
pub use presets_color::{GRAY_MIX, auto_brightness, auto_gray_mix, color_presets, gray_mix};
pub use replace::Replace;

use serde::{Deserialize, Serialize};

use hue_sat::Limits;

use crate::color::Rgba8;
use crate::fill::ColorRamp;
use crate::space::InkRows;

/// Input black and white, midtone gamma, and output range.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelsChannel {
    pub black: u8,
    pub white: u8,
    pub gamma: f32,
    pub out_black: u8,
    pub out_white: u8,
}

impl Default for LevelsChannel {
    fn default() -> Self {
        Self {
            black: 0,
            white: 255,
            gamma: 1.0,
            out_black: 0,
            out_white: 255,
        }
    }
}

fn yes() -> bool {
    true
}

/// Control points of one curve, in input order.
pub type CurvePoints = Vec<(u8, u8)>;

/// All channels together, then red, green and blue (or cyan, magenta and
/// yellow, or lightness, a and b), then black.
pub type LevelsSet = [LevelsChannel; 5];
pub type CurvesSet = [CurvePoints; 5];

/// A set of curves that change nothing.
pub fn straight_curves() -> CurvesSet {
    std::array::from_fn(|_| straight())
}

fn straight() -> CurvePoints {
    vec![(0, 0), (255, 255)]
}

/// Channel arrays are ordered as in `LevelsSet`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Adjustment {
    BrightnessContrast {
        brightness: i32,
        contrast: i32,
        /// The straight-line way before CS3. Files from before 0.3.1 do not
        /// say, and always used it.
        #[serde(default = "yes")]
        legacy: bool,
    },
    Levels(#[serde(with = "channels")] LevelsSet),
    Curves(#[serde(with = "channels")] CurvesSet),
    /// `ranges` are the shifts for reds, yellows, greens, cyans, blues and
    /// magentas, applied on top of the master ones.
    HueSaturation {
        hue: i32,
        saturation: i32,
        lightness: i32,
        colorize: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ranges: Option<Box<[[i32; 3]; 6]>>,
        /// The ranges' own limits, when they are not the usual ones.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limits: Option<Box<[Limits; 6]>>,
    },
    Exposure {
        stops: f32,
        offset: f32,
        gamma: f32,
    },
    Vibrance {
        vibrance: i32,
        saturation: i32,
    },
    /// Exposure, contrast and the tones by regions.
    Light(Light),
    /// White balance, vibrance and saturation.
    ColorVibrance(ColorVibrance),
    ClarityDehaze(ClarityDehaze),
    Grain(Grain),
    /// Red, green and blue shifts for shadows, midtones and highlights.
    ColorBalance {
        shadows: [i32; 3],
        midtones: [i32; 3],
        highlights: [i32; 3],
        #[serde(default)]
        keep_luminosity: bool,
    },
    /// How much each of red, green and blue contributes, in percent.
    ///
    /// With `others` (yellows, cyans, magentas) there are six sliders, as in
    /// Photoshop; `tint` colours the grey.
    BlackWhite {
        weights: [i32; 3],
        #[serde(default, skip_serializing_if = "Option::is_none")]
        others: Option<[i32; 3]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tint: Option<Rgba8>,
    },
    /// Dark and light are the two colours of the 0.1.0 map. A `ramp`, when
    /// present, has several colours and replaces them; dark and light then
    /// repeat its end colours.
    GradientMap {
        dark: Rgba8,
        light: Rgba8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ramp: Option<ColorRamp>,
    },
    Invert,
    Desaturate,
    Threshold {
        level: u8,
    },
    Posterize {
        levels: u8,
    },
    /// A colour filter in front of the lens; density is in percent.
    PhotoFilter {
        colour: Rgba8,
        density: i32,
        keep_luminosity: bool,
    },
    /// Each output channel is a mix of the three inputs plus a constant, in
    /// percent: rows are red, green, blue and grey, columns r, g, b, constant.
    ChannelMixer {
        mono: bool,
        rows: [[i32; 4]; 4],
        /// The rows of a CMYK picture; see `space::InkRows`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        inks: Option<Box<InkRows>>,
    },
    /// Cyan, magenta, yellow and black shifts, in percent, for reds, yellows,
    /// greens, cyans, blues, magentas, whites, neutrals and blacks.
    SelectiveColor {
        relative: bool,
        shifts: [[i32; 4]; 9],
    },
    /// A 3D colour lookup table from a `.cube` or `.3dl` file.
    ColorLookup(Lookup),
    /// Brightness redistributed by a table from the picture's histogram.
    Equalize {
        table: Vec<u8>,
    },
    /// Moves one family of colours to another.
    ReplaceColor(Replace),
    /// The colours of another picture; see `matching`.
    MatchColor(Matched),
}
