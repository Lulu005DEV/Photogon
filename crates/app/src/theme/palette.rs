//! The colors of the interface: four themes and three highlights. This is the
//! one place where they stand.
//!
//! The grays start from the scale that Adobe publishes with its design system
//! Spectrum (github.com/adobe/spectrum-design-data, Apache-2.0): 17, 27, 34,
//! 44, 50, 57, 68, 109, 138, 175, 219, 242 for dark and 243, 233, 225, 218,
//! 198, 143, 113, 80, 41, 19 for light. How Photoshop spreads them over its
//! own four themes is published only as a picture, so which gray goes where
//! here is a best fit.

use egui::Color32;
use serde::{Deserialize, Serialize};

/// The four themes, darkest first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shade {
    Darkest,
    #[default]
    Dark,
    Light,
    Lightest,
}

impl Shade {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Darkest, "Darkest"),
        (Self::Dark, "Dark"),
        (Self::Light, "Light"),
        (Self::Lightest, "Lightest"),
    ];

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Darkest | Self::Dark)
    }

    /// The theme nearest to a brightness of the slider that Photogon had up
    /// to 0.3.5, 0 to 1, which never made the text dark.
    pub fn of_slider(brightness: f32) -> Self {
        if brightness < 0.2 {
            Self::Darkest
        } else {
            Self::Dark
        }
    }
}

/// The color of what is selected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Highlight {
    Neutral,
    Blue,
    /// The orange of Photogon's icon.
    #[default]
    Ember,
}

impl Highlight {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Neutral, "Neutral"),
        (Self::Blue, "Blue"),
        (Self::Ember, "Orange"),
    ];
}

/// What the grays of a theme are for.
#[derive(Clone, Copy)]
pub(super) struct Grays {
    /// Round the picture, and behind the panels.
    pub surround: u8,
    /// Where things are typed, and the wells of sliders.
    pub field: u8,
    /// Behind the tabs of panels and documents.
    pub strip: u8,
    pub panel: u8,
    /// Buttons, and rows that stand out.
    pub raised: u8,
    pub hover: u8,
    /// Lines between things.
    pub border: u8,
    /// The edge of a field or an empty box.
    pub edge: u8,
    pub text: u8,
    pub text_dim: u8,
    /// Text on what is selected.
    pub text_strong: u8,
}

pub(super) const fn grays(shade: Shade) -> Grays {
    match shade {
        Shade::Darkest => Grays {
            surround: 17,
            field: 17,
            strip: 27,
            panel: 34,
            raised: 50,
            hover: 57,
            border: 50,
            edge: 109,
            text: 219,
            text_dim: 150,
            text_strong: 255,
        },
        Shade::Dark => Grays {
            surround: 34,
            field: 34,
            strip: 44,
            panel: 57,
            raised: 74,
            hover: 84,
            border: 40,
            edge: 122,
            text: 230,
            text_dim: 175,
            text_strong: 255,
        },
        Shade::Light => Grays {
            surround: 143,
            field: 243,
            strip: 175,
            panel: 198,
            raised: 218,
            hover: 233,
            border: 160,
            edge: 113,
            text: 19,
            text_dim: 72,
            text_strong: 0,
        },
        Shade::Lightest => Grays {
            surround: 218,
            field: 255,
            strip: 225,
            panel: 243,
            raised: 225,
            hover: 212,
            border: 206,
            edge: 143,
            text: 34,
            text_dim: 100,
            text_strong: 0,
        },
    }
}

/// The color that marks what is chosen, and what lies behind it there.
pub(super) const fn highlight(kind: Highlight, dark: bool) -> [Color32; 2] {
    let rgb = Color32::from_rgb;
    match (kind, dark) {
        (Highlight::Neutral, true) => [rgb(242, 242, 242), rgb(109, 109, 109)],
        (Highlight::Neutral, false) => [rgb(0, 0, 0), rgb(160, 160, 160)],
        (Highlight::Blue, true) => [rgb(125, 168, 255), rgb(33, 72, 158)],
        (Highlight::Blue, false) => [rgb(39, 77, 234), rgb(172, 207, 253)],
        (Highlight::Ember, true) => [rgb(255, 168, 82), rgb(178, 61, 0)],
        (Highlight::Ember, false) => [rgb(194, 78, 0), rgb(255, 218, 158)],
    }
}
