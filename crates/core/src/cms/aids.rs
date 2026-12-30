//! Overlays that help while editing selections and masks.

use serde::{Deserialize, Serialize};

/// How Quick Mask shows what is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickMaskLook {
    /// The colour lies over the selected area instead of the masked one.
    pub selected: bool,
    pub color: [u8; 3],
    /// Percent.
    pub opacity: u8,
}

impl Default for QuickMaskLook {
    fn default() -> Self {
        Self {
            selected: false,
            color: [255, 0, 0],
            opacity: 50,
        }
    }
}

/// Overlays that help while editing selections and masks. Like the rest of the
/// view they are not part of the document and never reach an export.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewAids {
    /// Quick Mask: the unselected area is tinted.
    pub quick_mask: bool,
    pub quick_look: QuickMaskLook,
    /// Show this layer's mask as a red tint over what it hides.
    pub mask_overlay: Option<crate::doc::LayerId>,
    /// Show nothing but this layer's mask, in grays.
    pub mask_alone: Option<crate::doc::LayerId>,
}
