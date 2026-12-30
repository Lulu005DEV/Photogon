//! Bevel and emboss.

use serde::{Deserialize, Serialize};

use super::contour::Contour;
use super::{no, yes};
use crate::blend::BlendMode;
use crate::color::Rgba8;
use crate::fill::PatternFill;

fn whole() -> f32 {
    100.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BevelStyle {
    /// A slope on the outside edge.
    Outer,
    /// A slope on the inside edge.
    Inner,
    /// Half inside, half outside.
    Emboss,
    /// Pushes the edge into the surface on both sides.
    Pillow,
    /// A slope along both sides of the layer's stroke.
    Stroke,
}

impl BevelStyle {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Outer, "Outer Bevel"),
        (Self::Inner, "Inner Bevel"),
        (Self::Emboss, "Emboss"),
        (Self::Pillow, "Pillow Emboss"),
        (Self::Stroke, "Stroke Emboss"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BevelTechnique {
    /// A rounded, blended slope.
    #[default]
    Smooth,
    /// A straight slope with a hard edge.
    ChiselHard,
    /// A straight slope, softened.
    ChiselSoft,
}

impl BevelTechnique {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Smooth, "Smooth"),
        (Self::ChiselHard, "Chisel Hard"),
        (Self::ChiselSoft, "Chisel Soft"),
    ];
}

/// A pattern pressed into the surface.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BevelTexture {
    #[serde(default = "yes")]
    pub enabled: bool,
    pub pattern: PatternFill,
    /// Percent; below zero the dark parts of the pattern stand up.
    pub depth: f32,
    pub invert: bool,
}

impl Default for BevelTexture {
    fn default() -> Self {
        Self {
            enabled: true,
            pattern: PatternFill::default(),
            depth: 100.0,
            invert: false,
        }
    }
}

/// Slopes and light as measured on files made in Photoshop; see
/// `composite/style/relief.rs`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bevel {
    #[serde(default = "yes")]
    pub enabled: bool,
    pub style: BevelStyle,
    pub technique: BevelTechnique,
    /// Raised (true) or pressed in (false).
    pub up: bool,
    /// How steep the slope is, percent.
    pub depth: f32,
    pub size: f32,
    /// Blurs the slope, in pixels.
    pub soften: f32,
    pub angle: f32,
    pub global_light: bool,
    /// Degrees of the light above the surface, 0 to 90.
    pub altitude: f32,
    /// Reshapes the slope's profile, while `contour_on`.
    pub contour: Contour,
    #[serde(default = "yes")]
    pub contour_on: bool,
    #[serde(default = "no")]
    pub contour_anti_alias: bool,
    /// How much of the slope the profile takes up, percent.
    #[serde(default = "whole")]
    pub contour_range: f32,
    #[serde(default)]
    pub texture: Option<BevelTexture>,
    /// Reshapes the light: how bright a slope is for how much it faces it.
    #[serde(default)]
    pub gloss: Contour,
    #[serde(default = "no")]
    pub gloss_anti_alias: bool,
    pub highlight_blend: BlendMode,
    pub highlight_color: Rgba8,
    pub highlight_opacity: f32,
    pub shadow_blend: BlendMode,
    pub shadow_color: Rgba8,
    pub shadow_opacity: f32,
}

impl Default for Bevel {
    fn default() -> Self {
        Self {
            enabled: true,
            style: BevelStyle::Inner,
            technique: BevelTechnique::Smooth,
            up: true,
            depth: 100.0,
            size: 5.0,
            soften: 0.0,
            angle: 120.0,
            global_light: true,
            altitude: 30.0,
            contour: Contour::linear(),
            contour_on: false,
            contour_anti_alias: false,
            contour_range: 50.0,
            texture: None,
            gloss: Contour::linear(),
            gloss_anti_alias: false,
            highlight_blend: BlendMode::Screen,
            highlight_color: [255, 255, 255, 255],
            highlight_opacity: 0.75,
            shadow_blend: BlendMode::Multiply,
            shadow_color: [0, 0, 0, 255],
            shadow_opacity: 0.75,
        }
    }
}
