//! Settings of the 0.2 selection tools (marquee styles, magnetic lasso, quick
//! selection, object selection and the adjustment brush).

use photogon_core::adjust::Adjustment;
use photogon_core::select::SelectOp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MarqueeStyle {
    #[default]
    Normal,
    /// Width to height, for example 16 : 9.
    FixedRatio,
    /// A rectangle of exactly this size, placed with a click.
    FixedSize,
}

/// What the Adjustment Brush paints.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdjustKind {
    #[default]
    Exposure,
    Brightness,
    Saturation,
    Vibrance,
}

impl AdjustKind {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Exposure, "Exposure"),
        (Self::Brightness, "Brightness"),
        (Self::Saturation, "Saturation"),
        (Self::Vibrance, "Vibrance"),
    ];

    /// The adjustment for `amount`, -100 to 100.
    pub fn adjustment(self, amount: i32) -> Adjustment {
        match self {
            Self::Exposure => Adjustment::Exposure {
                stops: amount as f32 / 50.0,
                offset: 0.0,
                gamma: 1.0,
            },
            Self::Brightness => Adjustment::BrightnessContrast {
                brightness: amount,
                contrast: 0,
                legacy: false,
            },
            Self::Saturation => Adjustment::HueSaturation {
                hue: 0,
                saturation: amount,
                lightness: 0,
                colorize: false,
                ranges: None,
                limits: None,
            },
            Self::Vibrance => Adjustment::Vibrance {
                vibrance: amount,
                saturation: 0,
            },
        }
    }

    pub fn label(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(k, _)| *k == self)
            .map_or("", |(_, name)| name)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PickOptions {
    pub marquee: MarqueeStyle,
    pub ratio: (f32, f32),
    pub fixed_size: (u32, u32),
    /// Magnetic Lasso: how far to look for an edge, its contrast threshold in
    /// percent, and the distance between automatic fastening points.
    pub lasso_width: u32,
    pub lasso_contrast: u32,
    pub lasso_frequency: u32,
    /// Quick Selection and Selection Brush.
    pub quick_size: f32,
    /// How different a colour may be and still join, in percent.
    pub quick_tolerance: u32,
    /// Stop at edges this strong, in percent.
    pub quick_edge: u32,
    /// What the next stroke does. New turns into Add once it was used.
    pub quick_op: SelectOp,
    /// Look at the whole picture instead of the active layer.
    pub quick_all_layers: bool,
    /// Fit the new edge to the picture and smooth it.
    pub quick_enhance: bool,
    /// Object Selection shows the object under the pointer.
    pub finder: bool,
    /// Object Selection is drawn round the object by hand, not as a box.
    pub object_lasso: bool,
    /// It looks at the whole picture instead of the active layer.
    pub object_all_layers: bool,
    /// Its edges have no soft pixels.
    pub object_hard: bool,
    pub adjust_kind: AdjustKind,
    pub adjust_amount: i32,
    pub adjust_size: f32,
    pub adjust_hardness: f32,
}

impl Default for PickOptions {
    fn default() -> Self {
        Self {
            marquee: MarqueeStyle::Normal,
            ratio: (1.0, 1.0),
            fixed_size: (100, 100),
            lasso_width: 10,
            lasso_contrast: 10,
            lasso_frequency: 40,
            quick_size: 24.0,
            quick_tolerance: 20,
            quick_edge: 12,
            quick_op: SelectOp::Replace,
            quick_all_layers: false,
            quick_enhance: false,
            finder: true,
            object_lasso: false,
            object_all_layers: true,
            object_hard: false,
            adjust_kind: AdjustKind::Exposure,
            adjust_amount: 30,
            adjust_size: 80.0,
            adjust_hardness: 0.3,
        }
    }
}
