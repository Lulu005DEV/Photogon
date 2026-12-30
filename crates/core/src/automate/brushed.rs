//! A stroke of a painting tool as an action keeps it.

use serde::{Deserialize, Serialize};

use super::packed::Packed;
use crate::color::Rgba8;
use crate::doc::{Document, LayerId};
use crate::paint::{BrushImages, BrushSettings, Stroke, StrokeKit, StrokeMode};

/// A stroke of the Brush, the Pencil or the Eraser.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Brushed {
    /// The tool, for the list.
    pub tool: String,
    /// The color it paints with; none erases.
    pub color: Option<Rgba8>,
    pub background: Rgba8,
    pub brush: BrushSettings,
    /// The tip, the texture and the second tip, where they are pictures.
    #[serde(default)]
    pub images: [Option<Packed>; 3],
    /// Across, down and the pressure of the pen.
    pub points: Vec<[f32; 3]>,
}

impl Brushed {
    pub(super) fn run(&self, doc: &mut Document, id: LayerId) -> bool {
        let Some(&[x, y, first]) = self.points.first() else {
            return false;
        };
        let [tip, texture, dual] = self.images.clone().map(|p| {
            let mask = p.as_ref().and_then(Packed::mask);
            mask.map(std::sync::Arc::new)
        });
        let kit = StrokeKit {
            images: BrushImages { tip, texture, dual },
            background: self.background,
            pressure: first,
            ..StrokeKit::default()
        };
        let mode = match self.color {
            Some(color) => StrokeMode::Paint(color),
            None if doc.is_background(id) => StrokeMode::Paint(self.background),
            None => StrokeMode::Erase,
        };
        let Some(mut stroke) = Stroke::begin_with(doc, id, mode, self.brush, kit, (x, y)) else {
            return false;
        };
        for &[x, y, pressure] in &self.points {
            stroke.line_to_pressed(doc, (x, y), pressure);
        }
        stroke.finish(doc);
        true
    }
}
