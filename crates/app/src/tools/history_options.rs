//! Settings of the History Brush and the Art History Brush.

use photogon_core::paint::{ArtKind, BrushSettings};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct HistoryOptions {
    pub brush: BrushSettings,
    pub art_brush: BrushSettings,
    /// The shape of the Art History Brush's marks.
    pub art_style: ArtKind,
    /// How wide around the pointer they land, in pixels.
    pub art_area: f32,
    /// Places this close to the source stay as they are, 0 to 1.
    pub art_tolerance: f32,
}

impl Default for HistoryOptions {
    fn default() -> Self {
        let brush = BrushSettings {
            size: 40.0,
            hardness: 0.5,
            ..BrushSettings::default()
        };
        Self {
            brush,
            art_brush: BrushSettings {
                size: 10.0,
                ..brush
            },
            art_style: ArtKind::TightShort,
            art_area: 50.0,
            art_tolerance: 0.0,
        }
    }
}
