//! Textures and dual tips, and the ways they meet the paint of a brush.

use super::parts::Control;
use serde::{Deserialize, Serialize};

/// How the paint and what breaks it up (a texture, a second tip) make one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Meeting {
    #[default]
    Multiply,
    Subtract,
    Darken,
    Overlay,
    ColorDodge,
    ColorBurn,
    LinearBurn,
    HardMix,
    LinearHeight,
    Height,
}

impl Meeting {
    pub const ALL: [(Self, &'static str); 10] = [
        (Self::Multiply, "Multiply"),
        (Self::Subtract, "Subtract"),
        (Self::Darken, "Darken"),
        (Self::Overlay, "Overlay"),
        (Self::ColorDodge, "Color Dodge"),
        (Self::ColorBurn, "Color Burn"),
        (Self::LinearBurn, "Linear Burn"),
        (Self::HardMix, "Hard Mix"),
        (Self::LinearHeight, "Linear Height"),
        (Self::Height, "Height"),
    ];

    /// Those a second tip can have.
    pub const DUAL: [(Self, &'static str); 8] = [
        (Self::Multiply, "Multiply"),
        (Self::Darken, "Darken"),
        (Self::Overlay, "Overlay"),
        (Self::ColorDodge, "Color Dodge"),
        (Self::ColorBurn, "Color Burn"),
        (Self::LinearBurn, "Linear Burn"),
        (Self::HardMix, "Hard Mix"),
        (Self::LinearHeight, "Linear Height"),
    ];

    /// What is left of the paint `c` where the other lets `v` through, both
    /// 0 to 1. There is never paint where the brush was not. The blend modes
    /// have their usual formulas; the two heights are Photogon's own: paint
    /// reaches as deep into the texture as it is thick.
    pub fn of(self, c: f32, v: f32) -> f32 {
        if c <= 0.0 {
            return 0.0;
        }
        let out = match self {
            Self::Multiply => c * v,
            Self::Subtract | Self::LinearBurn => c + v - 1.0,
            Self::Darken => c.min(v),
            Self::Overlay if c < 0.5 => 2.0 * c * v,
            Self::Overlay => 1.0 - 2.0 * (1.0 - c) * (1.0 - v),
            Self::ColorDodge => c / (1.0 - v).max(1e-4),
            Self::ColorBurn => 1.0 - (1.0 - c) / v.max(1e-4),
            Self::HardMix => (c + v - 1.0) * 24.0 + 0.5,
            Self::Height => c * 10.0 - (1.0 - v) * 9.0,
            Self::LinearHeight => (c * 10.0 - (1.0 - v) * 9.0).min(1.0) * (0.5 + 0.5 * c),
        };
        out.clamp(0.0, 1.0)
    }

    /// The same, with only so much (`depth`, 0 to 1) of the other's effect.
    pub fn at_depth(self, c: f32, v: f32, depth: f32) -> f32 {
        let depth = depth.clamp(0.0, 1.0);
        if self == Self::Multiply {
            return c * (1.0 - depth * (1.0 - v));
        }
        c + (self.of(c, v) - c) * depth
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Texture {
    pub enabled: bool,
    /// How strongly the texture breaks up the paint, 0 to 1.
    pub depth: f32,
    /// Percent of the texture's own size.
    pub scale: f32,
    pub invert: bool,
    /// How it and the paint make one.
    pub mode: Meeting,
    /// Changes the texture itself, each -1 to 1.
    pub brightness: f32,
    pub contrast: f32,
    /// Every dab has the texture in it, not the stroke as a whole. Only then
    /// can its depth change along the stroke.
    pub each_tip: bool,
    pub depth_jitter: f32,
    pub depth_control: Control,
    pub depth_min: f32,
}

impl Default for Texture {
    fn default() -> Self {
        Self {
            enabled: false,
            depth: 1.0,
            scale: 100.0,
            invert: false,
            mode: Meeting::Multiply,
            brightness: 0.0,
            contrast: 0.0,
            each_tip: false,
            depth_jitter: 0.0,
            depth_control: Control::Off,
            depth_min: 0.0,
        }
    }
}

/// A second tip that cuts into the first one (only where both paint).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dual {
    pub enabled: bool,
    /// Diameter of the second tip, in pixels.
    pub size: f32,
    pub spacing: f32,
    pub hardness: f32,
    pub scatter: f32,
    pub count: u8,
    pub mode: Meeting,
    /// Strays along the stroke as well as across it.
    pub both_axes: bool,
    /// Mirrors it at random.
    pub flip: bool,
}

impl Default for Dual {
    fn default() -> Self {
        Self {
            enabled: false,
            size: 12.0,
            spacing: 0.5,
            hardness: 1.0,
            scatter: 1.0,
            count: 1,
            mode: Meeting::Multiply,
            both_axes: true,
            flip: false,
        }
    }
}
