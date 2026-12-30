//! Editable descriptions behind text and shape layers. The layer's pixels are
//! a rendering of these and are regenerated whenever they change.

use serde::{Deserialize, Serialize};

use super::text_fx::{TextPath, TextWarp};
use super::text_style::{ParaStyle, StyleRun};
use crate::color::{BLACK, Rgba8};

/// How the edges of text are smoothed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AntiAlias {
    None,
    Sharp,
    Crisp,
    Strong,
    /// Plain coverage, as every text layer had before there was a choice.
    #[default]
    Smooth,
}

impl AntiAlias {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::None, "None"),
        (Self::Sharp, "Sharp"),
        (Self::Crisp, "Crisp"),
        (Self::Strong, "Strong"),
        (Self::Smooth, "Smooth"),
    ];
}

/// A 2D affine map `[a, b, c, d, e, f]`: x' = ax + cy + e, y' = bx + dy + f.
pub type Matrix = [f64; 6];

pub const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
    /// Justified, with the last line of each paragraph left, centred or right.
    JustifyLeft,
    JustifyCenter,
    JustifyRight,
    /// Justified, including the last line.
    JustifyAll,
}

impl TextAlign {
    /// Where an unjustified line sits: 0 left, 1 centre, 2 right.
    pub fn side(self) -> u8 {
        match self {
            Self::Left | Self::JustifyLeft | Self::JustifyAll => 0,
            Self::Center | Self::JustifyCenter => 1,
            Self::Right | Self::JustifyRight => 2,
        }
    }

    pub fn justified(self) -> bool {
        !matches!(self, Self::Left | Self::Center | Self::Right)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextSpec {
    pub text: String,
    /// Font family name; empty means the default sans serif.
    pub family: String,
    /// The family's style ("Light", "Bold Italic"); empty is the regular one.
    #[serde(default)]
    pub face: String,
    /// Em size in pixels.
    pub size: f32,
    pub color: Rgba8,
    pub bold: bool,
    pub italic: bool,
    pub align: TextAlign,
    /// Line spacing as a multiple of the size, where no run gives its own.
    pub leading: f32,
    /// Extra letter spacing in thousandths of an em.
    pub tracking: f32,
    /// Maps text space (origin on the first baseline) to the layer.
    pub transform: Matrix,
    /// Settings that differ along the text; empty when it is all one style.
    #[serde(default)]
    pub runs: Vec<StyleRun>,
    /// Per paragraph settings; paragraphs past the end use the defaults.
    #[serde(default)]
    pub paras: Vec<ParaStyle>,
    /// Width of a paragraph box, in pixels. `None` is point text, a single
    /// line per paragraph that never wraps.
    #[serde(default)]
    pub box_width: Option<f32>,
    /// Top and bottom of a paragraph box, in text space. Lines that do not fit
    /// are kept but not drawn. `None` is a box as tall as its text.
    #[serde(default)]
    pub box_span: Option<[f32; 2]>,
    /// The text is made as large as fits the paragraph box.
    #[serde(default)]
    pub fit_box: bool,
    #[serde(default)]
    pub warp: Option<TextWarp>,
    /// Text runs along this path instead of a straight line.
    #[serde(default)]
    pub on_path: Option<TextPath>,
    /// Upright characters stacked in columns (BASIC vertical type).
    #[serde(default)]
    pub vertical: bool,
    #[serde(default)]
    pub anti_alias: AntiAlias,
    /// In vertical type, letters that are not Chinese, Japanese or Korean lie
    /// on their right side.
    #[serde(default)]
    pub sideways: bool,
    /// The spelling checker passes over this layer (no language chosen).
    #[serde(default)]
    pub no_language: bool,
}

impl Default for TextSpec {
    fn default() -> Self {
        Self {
            text: String::new(),
            family: String::new(),
            face: String::new(),
            size: 48.0,
            color: BLACK,
            bold: false,
            italic: false,
            align: TextAlign::Left,
            leading: 1.2,
            tracking: 0.0,
            transform: IDENTITY,
            runs: Vec::new(),
            paras: Vec::new(),
            box_width: None,
            box_span: None,
            fit_box: false,
            warp: None,
            on_path: None,
            vertical: false,
            anti_alias: AntiAlias::Smooth,
            sideways: false,
            no_language: false,
        }
    }
}
