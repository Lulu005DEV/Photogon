//! Pieces shared by the effect readers and writers: colours, units, blend
//! modes, contours and gradients.

use ag_psd::psd::{BlendMode as Psd, Color, EffectContour, UnitsValue};

use super::Warnings;
use super::blend;
use crate::blend::BlendMode;
use crate::color::{Rgba8, from_f32};
use crate::doc::{Contour, MAX_EFFECT};

/// Collects notes about one layer.
pub struct Notes<'a> {
    pub layer: &'a str,
    pub warnings: &'a mut Warnings,
}

impl Notes<'_> {
    pub fn add(&mut self, problem: &str) {
        self.warnings.layer(problem, self.layer);
    }

    /// A colour of any kind Photoshop stores; none at all is black.
    pub fn color(&mut self, color: Option<&Color>) -> Rgba8 {
        let [r, g, b] = color.map_or([0.0; 3], super::raw::setting::setting);
        from_f32([r, g, b, 1.0])
    }

    /// A blend mode Photogon has; others become Normal with a note.
    pub fn blend(&mut self, mode: Option<Psd>) -> BlendMode {
        match mode.map(blend::from_psd) {
            None => BlendMode::Normal,
            Some(Some(m)) => m,
            Some(None) => {
                self.add("An effect blend mode Photogon does not have is drawn as Normal");
                BlendMode::Normal
            }
        }
    }
}

pub fn unit(value: Option<f64>, default: f32) -> f32 {
    value.map_or(default, |v| v as f32).clamp(0.0, 1.0)
}

pub fn length(value: Option<UnitsValue>) -> f32 {
    value.map_or(0.0, |v| (v.value as f32).clamp(0.0, MAX_EFFECT))
}

pub fn contour_in(c: Option<&EffectContour>) -> Contour {
    let Some(c) = c.filter(|c| c.curve.len() >= 2) else {
        return Contour::linear();
    };
    let mut points: Vec<(f32, f32)> = c
        .curve
        .iter()
        .map(|p| {
            (
                (p.x / 255.0).clamp(0.0, 1.0) as f32,
                (p.y / 255.0).clamp(0.0, 1.0) as f32,
            )
        })
        .collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    Contour::lines(points)
}
