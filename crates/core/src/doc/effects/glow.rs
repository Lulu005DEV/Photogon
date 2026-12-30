//! Outer glow and inner glow.

use serde::{Deserialize, Serialize};

use super::contour::Contour;
use super::yes;
use crate::blend::BlendMode;
use crate::color::Rgba8;
use crate::fill::GradientFill;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlowSource {
    /// Glows in from the edge.
    #[default]
    Edge,
    /// Glows out from the middle.
    Center,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlowTechnique {
    /// Blurred.
    #[default]
    Softer,
    /// Follows the shape's outline exactly.
    Precise,
}

fn half() -> f32 {
    50.0
}

/// A glow. Used for outer glows (outside the layer) and inner glows (inside).
/// Fields added in 0.2 read as what 0.1.0 drew when a file lacks them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Glow {
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub blend: BlendMode,
    pub color: Rgba8,
    /// When set, the glow takes its colour from this gradient instead of
    /// `color`: the left end where the glow fades out, the right end at the
    /// edge of the layer. Only the gradient's ramp is used.
    #[serde(default)]
    pub gradient: Option<GradientFill>,
    pub opacity: f32,
    /// Grain in the glow, percent.
    #[serde(default)]
    pub noise: f32,
    #[serde(default)]
    pub technique: GlowTechnique,
    /// Inner glow only.
    #[serde(default)]
    pub source: GlowSource,
    /// How far the solid part grows before it softens, percent of `size`.
    #[serde(default)]
    pub spread: f32,
    pub size: f32,
    /// How much of the fade is used, percent: less makes the glow solid
    /// closer to the edge.
    #[serde(default = "half")]
    pub range: f32,
    #[serde(default)]
    pub contour: Contour,
    /// Smooths the jumps a contour makes.
    #[serde(default)]
    pub anti_alias: bool,
}

pub type OuterGlow = Glow;
pub type InnerGlow = Glow;

impl Default for Glow {
    fn default() -> Self {
        Self {
            enabled: true,
            blend: BlendMode::Screen,
            color: [255, 226, 150, 255],
            gradient: None,
            opacity: 0.8,
            noise: 0.0,
            technique: GlowTechnique::Softer,
            source: GlowSource::Edge,
            spread: 0.0,
            size: 16.0,
            range: half(),
            contour: Contour::linear(),
            anti_alias: false,
        }
    }
}

impl Glow {
    /// The starting values of a new inner glow.
    pub fn inner() -> Self {
        Self {
            size: 10.0,
            ..Self::default()
        }
    }
}
