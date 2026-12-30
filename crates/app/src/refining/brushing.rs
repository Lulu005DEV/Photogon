//! The tools down the left side of Select and Mask.

use crate::icons::Icon;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Brushing {
    #[default]
    Quick,
    /// The Refine Edge Brush.
    Edge,
    Brush,
    Object,
    Lasso,
    Hand,
    Zoom,
}

impl Brushing {
    pub const ALL: [(Self, Icon, &'static str, egui::Key); 7] = [
        (
            Self::Quick,
            Icon::QuickSelect,
            "Quick Selection Tool (W)",
            egui::Key::W,
        ),
        (
            Self::Edge,
            Icon::RefineEdge,
            "Refine Edge Brush (R)",
            egui::Key::R,
        ),
        (Self::Brush, Icon::Brush, "Brush Tool (B)", egui::Key::B),
        (
            Self::Object,
            Icon::ObjectSelect,
            "Object Selection Tool (O)",
            egui::Key::O,
        ),
        (Self::Lasso, Icon::Lasso, "Lasso Tool (L)", egui::Key::L),
        (Self::Hand, Icon::Hand, "Hand Tool (H)", egui::Key::H),
        (Self::Zoom, Icon::Zoom, "Zoom Tool (Z)", egui::Key::Z),
    ];

    /// Has a size and is drawn as a ring.
    pub fn is_brush(self) -> bool {
        matches!(self, Self::Quick | Self::Edge | Self::Brush)
    }
}
