//! What History calls the work of a tool.

use super::Tool;

impl Tool {
    /// The name with "Tool" in it, as tooltips and flyouts give it.
    pub fn full_name(self) -> String {
        let name = match self {
            Self::Text => "Horizontal Type",
            Self::TypeMask => "Horizontal Type Mask",
            other => other.label(),
        };
        match name.strip_suffix(" (basic)") {
            Some(plain) => format!("{plain} Tool (basic)"),
            None => format!("{name} Tool"),
        }
    }

    /// The name of the history step a tool leaves.
    pub fn step(self) -> &'static str {
        match self {
            Self::Brush => "Brush Tool",
            Self::Pencil => "Pencil Tool",
            Self::MixerBrush => "Mixer Brush Tool",
            Self::ColorReplace => "Color Replacement Tool",
            Self::BackgroundEraser => "Background Eraser",
            Self::Remove => "Remove Tool",
            Self::RedEye => "Red Eye Tool",
            Self::Patch => "Patch Selection",
            Self::ContentMove => "Content-Aware Move",
            Self::Blur => "Blur Tool",
            Self::Sharpen => "Sharpen Tool",
            Self::Smudge => "Smudge Tool",
            Self::Dodge => "Dodge Tool",
            Self::Burn => "Burn Tool",
            Self::Sponge => "Sponge Tool",
            Self::HistoryBrush => "History Brush",
            Self::ArtHistoryBrush => "Art History Brush",
            Self::QuickSelect => "Quick Selection",
            Self::ObjectSelect => "Object Selection",
            Self::SelectionBrush => "Selection Brush",
            Self::Text | Self::TypeMask | Self::VerticalText | Self::VerticalTypeMask => {
                "Type Tool"
            }
            Self::Rectangle => "Rectangle Tool",
            Self::Ellipse => "Ellipse Tool",
            Self::Triangle => "Triangle Tool",
            Self::Polygon => "Polygon Tool",
            Self::Line => "Line Tool",
            Self::CustomShape => "Custom Shape Tool",
            Self::Pen | Self::FreeformPen | Self::CurvaturePen => "Pen Tool",
            other => other.label(),
        }
    }
}
