//! Parts of the picture with sliders of their own.

use serde::{Deserialize, Serialize};

use super::found::Found;
use super::knobs::Knobs;
use crate::doc::CombineOp;

/// A place on the picture, 0 to 1 across and down, before crop and geometry.
pub type Place = [f32; 2];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub points: Vec<Place>,
    /// Radius as a part of the picture's longer side.
    pub size: f32,
    /// 0 to 1: how much of the brush is a soft edge.
    pub feather: f32,
    /// 0 to 1: how much one stroke puts down.
    pub flow: f32,
    #[serde(default)]
    pub erase: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Brush(Vec<Stroke>),
    /// Full at `from` and before it, nothing at `to` and after.
    Linear {
        from: Place,
        to: Place,
    },
    /// Full in the middle; `radii` are parts of the longer side.
    Radial {
        center: Place,
        radii: [f32; 2],
        /// Degrees.
        angle: f32,
        /// 0 to 100.
        feather: f32,
    },
    /// Colors like the ones picked, as sRGB.
    Color {
        picked: Vec<[f32; 3]>,
        range: f32,
    },
    /// Brightness from 0 to 1: nothing, full, full, nothing.
    Luminance([f32; 4]),
    /// The subject or the sky, as it was found.
    Found(Found),
}

impl Shape {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Brush(_) => "Brush",
            Self::Linear { .. } => "Linear Gradient",
            Self::Radial { .. } => "Radial Gradient",
            Self::Color { .. } => "Color Range",
            Self::Luminance(_) => "Luminance Range",
            Self::Found(f) => f.what.name(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaskPart {
    /// `Exclude` is not offered here.
    pub op: CombineOp,
    #[serde(default)]
    pub invert: bool,
    pub shape: Shape,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mask {
    pub name: String,
    pub shown: bool,
    pub parts: Vec<MaskPart>,
    #[serde(default)]
    pub invert: bool,
    /// 0 to 200 percent of the sliders.
    pub amount: f32,
    pub knobs: Knobs,
}

impl Mask {
    pub fn new(name: String, shape: Shape) -> Self {
        Self {
            name,
            shown: true,
            parts: vec![MaskPart {
                op: CombineOp::Add,
                invert: false,
                shape,
            }],
            invert: false,
            amount: 100.0,
            knobs: Knobs::default(),
        }
    }

    pub fn works(&self) -> bool {
        self.shown && self.amount > 0.0 && !self.knobs.is_zero() && !self.parts.is_empty()
    }
}
