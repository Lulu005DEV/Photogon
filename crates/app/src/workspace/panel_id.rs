//! The panels Photogon has, and their names.

use serde::{Deserialize, Serialize};

macro_rules! panels {
    ($($name:ident, $title:literal;)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum PanelId {
            $($name),+
        }

        impl PanelId {
            pub const ALL: &'static [Self] = &[$(Self::$name),+];

            /// The name in the Window menu; also what `reveal` asks for.
            pub fn title(self) -> &'static str {
                match self {
                    $(Self::$name => $title),+
                }
            }
        }
    };
}

// In the order of the Window menu.
panels! {
    Actions, "Actions (basic)";
    Adjustments, "Adjustments";
    BrushSettings, "Brush Settings";
    Brushes, "Brushes";
    Channels, "Channels";
    Character, "Character";
    CloneSource, "Clone Source";
    Colour, "Color";
    Glyphs, "Glyphs";
    Gradients, "Gradients";
    Histogram, "Histogram";
    History, "History";
    Info, "Info";
    LayerComps, "Layer Comps";
    Layers, "Layers";
    Measurements, "Measurements";
    Navigator, "Navigator";
    Notes, "Notes";
    Paragraph, "Paragraph";
    Paths, "Paths";
    Patterns, "Patterns";
    Properties, "Properties";
    Shapes, "Shapes";
    Styles, "Styles";
    Swatches, "Swatches";
    Timeline, "Timeline (basic)";
    ToolPresets, "Tool Presets";
    TypeStyles, "Type Styles";
}

impl PanelId {
    pub fn from_title(title: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|p| p.title() == title)
    }

    /// The name on the panel's tab, without the "(basic)" that the Window
    /// menu and the tab's tooltip carry.
    pub fn tab(self) -> &'static str {
        let title = self.title();
        title.strip_suffix(" (basic)").unwrap_or(title)
    }

    /// How big the panel is when it opens in a window of its own.
    pub fn float_size(self) -> [f32; 2] {
        match self {
            Self::Timeline => [720.0, 260.0],
            Self::Info | Self::Navigator | Self::Notes => [260.0, 260.0],
            Self::Properties | Self::BrushSettings | Self::Layers => [290.0, 460.0],
            Self::Brushes | Self::Character | Self::Glyphs => [290.0, 400.0],
            _ => [280.0, 340.0],
        }
    }
}
