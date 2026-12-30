//! Settings of the erasers and of Color Replacement.

use photogon_core::blend::BlendMode;
use photogon_core::paint::fill::FloodSettings;
use photogon_core::paint::{BrushSettings, Limits, Sampling};

/// What the Eraser rubs out with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EraserMode {
    #[default]
    Brush,
    /// Hard-edged, like the Pencil.
    Pencil,
    /// A square that stays the same size on screen at any zoom.
    Block,
}

impl EraserMode {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Brush, "Brush"),
        (Self::Pencil, "Pencil"),
        (Self::Block, "Block"),
    ];

    /// The side of the block, in screen pixels.
    pub const BLOCK: f32 = 16.0;

    /// The brush to erase with at `scale` screen pixels to a picture pixel.
    pub fn brush(self, brush: BrushSettings, scale: f32) -> BrushSettings {
        match self {
            Self::Brush => brush,
            Self::Pencil => BrushSettings {
                aliased: true,
                hardness: 1.0,
                ..brush
            },
            Self::Block => BrushSettings::block((Self::BLOCK / scale.max(1e-3)).max(1.0)),
        }
    }
}

/// What the eraser tools remember between uses.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EraserOptions {
    pub mode: EraserMode,
    /// Bring back the state marked in the History panel instead of clearing.
    pub to_history: bool,
    pub background: BrushSettings,
    /// 0 to 1: how far from the sampled colour still counts as the same.
    pub background_tolerance: f32,
    pub background_sampling: Sampling,
    pub background_limits: Limits,
    /// Leave the foreground color alone.
    pub protect_foreground: bool,
    pub replace: BrushSettings,
    pub replace_tolerance: f32,
    pub replace_sampling: Sampling,
    pub replace_limits: Limits,
    /// What of the foreground color is painted: Hue, Saturation, Color or
    /// Luminosity.
    pub replace_mode: BlendMode,
    pub replace_anti_alias: bool,
    pub magic: FloodSettings,
    pub magic_opacity: f32,
    pub magic_anti_alias: bool,
}

impl Default for EraserOptions {
    fn default() -> Self {
        let brush = BrushSettings {
            size: 40.0,
            ..BrushSettings::default()
        };
        Self {
            mode: EraserMode::Brush,
            to_history: false,
            background: brush,
            background_tolerance: 0.2,
            background_sampling: Sampling::Continuous,
            background_limits: Limits::Contiguous,
            protect_foreground: false,
            replace: brush,
            replace_tolerance: 0.2,
            replace_sampling: Sampling::Continuous,
            replace_limits: Limits::Contiguous,
            replace_mode: BlendMode::Color,
            replace_anti_alias: true,
            magic: FloodSettings {
                tolerance: 32,
                contiguous: true,
                all_layers: false,
                ..FloodSettings::default()
            },
            magic_opacity: 1.0,
            magic_anti_alias: true,
        }
    }
}
