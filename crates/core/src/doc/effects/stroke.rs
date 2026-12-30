//! A line traced around the layer's shape.

use serde::{Deserialize, Serialize};

use super::yes;
use crate::blend::BlendMode;
use crate::color::Rgba8;
use crate::fill::{GradientFill, PatternFill};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrokePosition {
    Outside,
    Inside,
    Center,
}

/// What the line is made of.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum StrokeFill {
    /// The stroke's `color`.
    #[default]
    Color,
    Gradient(GradientFill),
    Pattern(PatternFill),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outline {
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub blend: BlendMode,
    pub color: Rgba8,
    #[serde(default)]
    pub fill: StrokeFill,
    pub opacity: f32,
    pub size: f32,
    pub position: StrokePosition,
}

impl Default for Outline {
    fn default() -> Self {
        Self {
            enabled: true,
            blend: BlendMode::Normal,
            color: [0, 0, 0, 255],
            fill: StrokeFill::Color,
            opacity: 1.0,
            size: 3.0,
            position: StrokePosition::Outside,
        }
    }
}
