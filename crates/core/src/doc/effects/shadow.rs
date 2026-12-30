//! Drop shadow and inner shadow.

use serde::{Deserialize, Serialize};

use super::contour::Contour;
use super::{no, yes};
use crate::blend::BlendMode;
use crate::color::Rgba8;

/// A shadow. Used for drop shadows (cast behind the layer) and inner shadows
/// (cast inside it, where `spread` is Photoshop's "choke").
///
/// Fields added in 0.2 read as what 0.1.0 drew when a file lacks them: Normal
/// blend, own angle, no spread, no noise. `Default` gives the values a new
/// effect starts with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub blend: BlendMode,
    pub color: Rgba8,
    /// 0.0 to 1.0.
    pub opacity: f32,
    /// Direction the light comes from, in degrees anticlockwise from the right.
    pub angle: f32,
    /// Follow the document's shared light instead of `angle`.
    #[serde(default = "no")]
    pub global_light: bool,
    pub distance: f32,
    /// How far the solid part grows before it softens, percent of `size`.
    #[serde(default)]
    pub spread: f32,
    /// Softness in pixels.
    pub size: f32,
    /// Grain in the shadow, percent.
    #[serde(default)]
    pub noise: f32,
    #[serde(default)]
    pub contour: Contour,
    /// Smooths the jumps a contour makes.
    #[serde(default = "no")]
    pub anti_alias: bool,
    /// Drop shadow only: the shadow does not show through the layer where its
    /// fill is see-through.
    #[serde(default = "yes")]
    pub knocked_out: bool,
}

pub type DropShadow = Shadow;
pub type InnerShadow = Shadow;

impl Default for Shadow {
    fn default() -> Self {
        Self {
            enabled: true,
            blend: BlendMode::Multiply,
            color: [0, 0, 0, 255],
            opacity: 0.6,
            angle: 120.0,
            global_light: true,
            distance: 10.0,
            spread: 0.0,
            size: 12.0,
            noise: 0.0,
            contour: Contour::linear(),
            anti_alias: false,
            knocked_out: true,
        }
    }
}

impl Shadow {
    /// The starting values of a new inner shadow.
    pub fn inner() -> Self {
        Self {
            distance: 5.0,
            size: 6.0,
            ..Self::default()
        }
    }
}
