//! Everything the Camera Raw window can set. A picture with none of it set
//! comes out as it went in.

use serde::{Deserialize, Serialize};

use super::knobs::Knobs;
use super::masks::Mask;
pub use super::parts::{
    Crop, Curve, Geometry, Glow, GlowKind, Grading, Lut, Optics, PointColor, Repair, RepairKind,
    Wheel,
};

/// What a slider that is off zero by default starts at.
pub const SHARPEN: [f32; 4] = [0.0, 1.0, 25.0, 0.0];
pub const NOISE: [f32; 6] = [0.0, 50.0, 0.0, 0.0, 50.0, 50.0];
pub const VIGNETTE: [f32; 5] = [0.0, 50.0, 0.0, 50.0, 0.0];
pub const GRAIN: [f32; 3] = [0.0, 25.0, 50.0];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Develop {
    pub knobs: Knobs,
    /// Temperature in kelvin and tint, for raw photos.
    pub kelvin: Option<[f32; 2]>,
    pub curve: Curve,
    /// Hue, saturation and luminance for red, orange, yellow, green, aqua,
    /// blue, purple and magenta.
    pub mixer: [[f32; 3]; 8],
    pub points: Vec<PointColor>,
    pub grading: Grading,
    /// Amount, radius, detail, masking.
    pub sharpen: [f32; 4],
    /// Brightness: amount, detail, contrast. Color: amount, detail, smoothness.
    pub noise: [f32; 6],
    pub glow: Glow,
    /// Amount, midpoint, roundness, feather, highlights.
    pub vignette: [f32; 5],
    /// Amount, size, roughness.
    pub grain: [f32; 3],
    pub optics: Optics,
    pub geometry: Geometry,
    /// Shadow tint; hue and saturation of red, green and blue.
    pub calibration: [f32; 7],
    pub crop: Option<Crop>,
    pub repairs: Vec<Repair>,
    pub masks: Vec<Mask>,
}

impl Default for Develop {
    fn default() -> Self {
        Self {
            knobs: Knobs::default(),
            kelvin: None,
            curve: Curve::default(),
            mixer: [[0.0; 3]; 8],
            points: Vec::new(),
            grading: Grading::default(),
            sharpen: SHARPEN,
            noise: NOISE,
            glow: Glow::default(),
            vignette: VIGNETTE,
            grain: GRAIN,
            optics: Optics::default(),
            geometry: Geometry::default(),
            calibration: [0.0; 7],
            crop: None,
            repairs: Vec::new(),
            masks: Vec::new(),
        }
    }
}

impl Develop {
    /// What a raw photo starts with: some sharpening, and no colored noise.
    pub fn raw() -> Self {
        Self {
            sharpen: [40.0, 1.0, 25.0, 0.0],
            noise: [0.0, 50.0, 0.0, 25.0, 50.0, 50.0],
            ..Self::default()
        }
    }

    /// The same cut and shape, but nothing done to the colors: the picture
    /// before.
    pub fn before(&self, start: &Self) -> Self {
        Self {
            crop: self.crop,
            geometry: self.geometry.clone(),
            optics: Optics {
                distortion: self.optics.distortion,
                ..start.optics
            },
            ..start.clone()
        }
    }

    /// Whether anything needs pixels from elsewhere than their own place.
    pub fn moves(&self) -> bool {
        let o = &self.optics;
        self.crop.is_some()
            || self.geometry != Geometry::default()
            || o.distortion != 0.0
            || o.fringe != [0.0; 2]
    }
}
