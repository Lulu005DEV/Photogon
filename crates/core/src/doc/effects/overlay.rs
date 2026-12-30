//! Colour, gradient and pattern overlays, and satin.

use serde::{Deserialize, Serialize};

use super::contour::Contour;
use super::{no, yes};
use crate::blend::BlendMode;
use crate::color::Rgba8;
use crate::fill::{GradientFill, PatternFill};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColorOverlay {
    #[serde(default = "yes")]
    pub enabled: bool,
    pub blend: BlendMode,
    pub color: Rgba8,
    pub opacity: f32,
}

impl Default for ColorOverlay {
    fn default() -> Self {
        Self {
            enabled: true,
            blend: BlendMode::Normal,
            color: [255, 0, 0, 255],
            opacity: 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GradientOverlay {
    #[serde(default = "yes")]
    pub enabled: bool,
    pub blend: BlendMode,
    pub gradient: GradientFill,
    pub opacity: f32,
}

impl Default for GradientOverlay {
    fn default() -> Self {
        Self {
            enabled: true,
            blend: BlendMode::Normal,
            gradient: GradientFill::default(),
            opacity: 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatternOverlay {
    #[serde(default = "yes")]
    pub enabled: bool,
    pub blend: BlendMode,
    pub pattern: PatternFill,
    pub opacity: f32,
}

impl Default for PatternOverlay {
    fn default() -> Self {
        Self {
            enabled: true,
            blend: BlendMode::Normal,
            pattern: PatternFill::default(),
            opacity: 1.0,
        }
    }
}

/// Soft, silky shading made from two offset copies of the shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Satin {
    #[serde(default = "yes")]
    pub enabled: bool,
    pub blend: BlendMode,
    pub color: Rgba8,
    pub opacity: f32,
    pub angle: f32,
    #[serde(default = "no")]
    pub global_light: bool,
    pub distance: f32,
    pub size: f32,
    pub invert: bool,
    pub contour: Contour,
    /// Smooths the jumps a contour makes.
    #[serde(default = "no")]
    pub anti_alias: bool,
}

impl Default for Satin {
    fn default() -> Self {
        Self {
            enabled: true,
            blend: BlendMode::Multiply,
            color: [0, 0, 0, 255],
            opacity: 0.5,
            angle: 19.0,
            global_light: false,
            distance: 11.0,
            size: 14.0,
            invert: true,
            contour: Contour::linear(),
            anti_alias: false,
        }
    }
}
