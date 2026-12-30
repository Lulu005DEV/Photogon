//! Warp and text-on-a-path settings of a text layer.

use serde::{Deserialize, Serialize};

use super::shape_spec::PathCmd;
use super::text_dynamic::Dynamic;

/// The shapes text can be bent into, as measured on Photoshop's own files
/// (`text/warp.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WarpStyle {
    Arc,
    ArcLower,
    ArcUpper,
    Arch,
    Bulge,
    ShellLower,
    ShellUpper,
    Flag,
    Wave,
    Fish,
    Rise,
    FishEye,
    Inflate,
    Squeeze,
    Twist,
}

impl WarpStyle {
    pub const ALL: [Self; 15] = [
        Self::Arc,
        Self::ArcLower,
        Self::ArcUpper,
        Self::Arch,
        Self::Bulge,
        Self::ShellLower,
        Self::ShellUpper,
        Self::Flag,
        Self::Wave,
        Self::Fish,
        Self::Rise,
        Self::FishEye,
        Self::Inflate,
        Self::Squeeze,
        Self::Twist,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Arc => "Arc",
            Self::ArcLower => "Arc Lower",
            Self::ArcUpper => "Arc Upper",
            Self::Arch => "Arch",
            Self::Bulge => "Bulge",
            Self::ShellLower => "Shell Lower",
            Self::ShellUpper => "Shell Upper",
            Self::Flag => "Flag",
            Self::Wave => "Wave",
            Self::Fish => "Fish",
            Self::Rise => "Rise",
            Self::FishEye => "Fisheye",
            Self::Inflate => "Inflate",
            Self::Squeeze => "Squeeze",
            Self::Twist => "Twist",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextWarp {
    pub style: WarpStyle,
    /// -1 to 1; the sign flips the direction.
    pub bend: f32,
    /// -1 to 1: makes one edge wider than the other.
    pub h_distort: f32,
    /// -1 to 1: makes one side taller than the other.
    pub v_distort: f32,
    /// Bend along the vertical axis instead of the horizontal one.
    pub vertical: bool,
}

impl TextWarp {
    pub fn new(style: WarpStyle) -> Self {
        Self {
            style,
            bend: 0.5,
            h_distort: 0.0,
            v_distort: 0.0,
            vertical: false,
        }
    }
}

/// A path that text runs along.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextPath {
    pub commands: Vec<PathCmd>,
    /// Pixels along the path where the text starts.
    pub start: f32,
    /// Run the other way, which puts the text on the other side.
    pub flip: bool,
    /// The text sizes itself to fill the path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamic: Option<Dynamic>,
}
