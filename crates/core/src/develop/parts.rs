//! The groups of settings of the Camera Raw window.

use serde::{Deserialize, Serialize};

use super::masks::Place;
use crate::adjust::Lookup;

type Points = Vec<(u8, u8)>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Curve {
    /// Highlights, lights, darks, shadows: -100 to 100.
    pub regions: [f32; 4],
    /// Where the four meet, in percent.
    pub splits: [f32; 3],
    /// For all colors, then red, green and blue. Empty is a straight line.
    pub points: [Points; 4],
}

impl Default for Curve {
    fn default() -> Self {
        Self {
            regions: [0.0; 4],
            splits: [25.0, 50.0, 75.0],
            points: Default::default(),
        }
    }
}

/// One color of the picture, shifted on its own.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PointColor {
    /// As it was picked, sRGB.
    pub color: [f32; 3],
    /// Hue, saturation and luminance: -100 to 100.
    pub shift: [f32; 3],
    /// 0 to 100: how unlike the color may be.
    pub range: f32,
}

/// One wheel of Color Grading: hue in degrees, saturation 0 to 100 and
/// luminance -100 to 100.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Wheel {
    pub hue: f32,
    pub saturation: f32,
    pub luminance: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lut {
    pub table: Lookup,
    /// 0 to 100.
    pub amount: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grading {
    /// Shadows, midtones, highlights, everything.
    pub wheels: [Wheel; 4],
    pub blending: f32,
    pub balance: f32,
    pub luts: Vec<Lut>,
}

impl Default for Grading {
    fn default() -> Self {
        Self {
            wheels: [Wheel::default(); 4],
            blending: 50.0,
            balance: 0.0,
            luts: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlowKind {
    #[default]
    Bloom,
    Diffusion,
    Halation,
    Motion,
    Streak,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Glow {
    pub kind: GlowKind,
    pub amount: f32,
    pub size: f32,
    /// How bright a place must be to glow, 0 to 100.
    pub range: f32,
    /// -100 (cool) to 100 (warm).
    pub warmth: f32,
    /// Degrees, for Motion and Streak.
    pub angle: f32,
}

impl Default for Glow {
    fn default() -> Self {
        Self {
            kind: GlowKind::Bloom,
            amount: 0.0,
            size: 30.0,
            range: 60.0,
            warmth: 0.0,
            angle: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Optics {
    pub distortion: f32,
    /// Brightens the corners against a lens that darkens them.
    pub vignette: f32,
    pub midpoint: f32,
    /// Red against green and blue against yellow, as scales.
    pub fringe: [f32; 2],
    /// Amounts, 0 to 20, and hues from 0 to 100, of Defringe.
    pub purple: f32,
    pub purple_hues: [f32; 2],
    pub green: f32,
    pub green_hues: [f32; 2],
}

impl Default for Optics {
    fn default() -> Self {
        Self {
            distortion: 0.0,
            vignette: 0.0,
            midpoint: 50.0,
            fringe: [0.0; 2],
            purple: 0.0,
            purple_hues: [30.0, 70.0],
            green: 0.0,
            green_hues: [40.0, 60.0],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Geometry {
    /// Lines that should stand upright or lie level, drawn on the picture.
    pub guides: Vec<[Place; 2]>,
    pub vertical: f32,
    pub horizontal: f32,
    pub rotate: f32,
    pub aspect: f32,
    pub scale: f32,
    pub shift: [f32; 2],
    /// Enlarges until no empty corner shows.
    pub fill: bool,
}

impl Default for Geometry {
    fn default() -> Self {
        Self {
            guides: Vec::new(),
            vertical: 0.0,
            horizontal: 0.0,
            rotate: 0.0,
            aspect: 0.0,
            scale: 100.0,
            shift: [0.0; 2],
            fill: false,
        }
    }
}

/// The picture cut to a rectangle that may be turned.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    /// Left, top, right and bottom, from 0 to 1.
    pub edges: [f32; 4],
    /// Degrees, -45 to 45.
    pub angle: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepairKind {
    Heal,
    Clone,
    RedEye,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Repair {
    pub kind: RepairKind,
    /// The stroke, or one point.
    pub points: Vec<Place>,
    /// Radius as a part of the longer side.
    pub size: f32,
    pub feather: f32,
    pub opacity: f32,
    /// From the spot to where it takes from. `None`: found by itself.
    pub from: Option<Place>,
}
