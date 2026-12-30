//! What New Document makes from its settings.

use photogon_core::cms::Profile;
use photogon_core::color::{BLACK, WHITE};
use photogon_core::doc::MAX_EDGE;
use photogon_core::mode::{BitmapMethod, ModeRequest};
use photogon_core::units::Unit;
use photogon_core::{Depth, Document, Rgba8};
use serde::{Deserialize, Serialize};

use crate::dialogs::presets::Preset;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fill {
    White,
    Black,
    Foreground,
    Background,
    Transparent,
    /// The color in `NewDocument::custom`.
    Custom,
}

impl Fill {
    pub(super) const ALL: [(Self, &'static str); 6] = [
        (Self::White, "White"),
        (Self::Black, "Black"),
        (Self::Background, "Background Color"),
        (Self::Foreground, "Foreground Color"),
        (Self::Transparent, "Transparent"),
        (Self::Custom, "Custom"),
    ];
}

/// The color modes a new document can start in. Indexed and Duotone need
/// choices of their own, so they are reached through Image > Mode.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NewMode {
    Rgb,
    Gray,
    Lab,
    Cmyk,
    Bitmap,
}

impl NewMode {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Bitmap, "Bitmap"),
        (Self::Gray, "Grayscale"),
        (Self::Rgb, "RGB Color"),
        (Self::Cmyk, "CMYK Color"),
        (Self::Lab, "Lab Color"),
    ];

    /// CMYK and Lab have no 32 bits, and Bitmap has one of its own.
    pub fn goes_with(self, depth: Depth) -> bool {
        depth != Depth::Float || matches!(self, Self::Rgb | Self::Gray)
    }

    fn request(self) -> Option<ModeRequest> {
        match self {
            Self::Rgb => None,
            Self::Gray => Some(ModeRequest::Gray),
            Self::Lab => Some(ModeRequest::Lab),
            Self::Cmyk => Some(ModeRequest::Cmyk),
            Self::Bitmap => Some(ModeRequest::Bitmap(BitmapMethod::Threshold(0.5))),
        }
    }

    pub(super) fn label(self) -> &'static str {
        Self::ALL.iter().find(|m| m.0 == self).map_or("", |m| m.1)
    }
}

/// A size someone kept or used before.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedSize {
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub unit: Unit,
    pub dpi: f32,
}

pub struct NewDocument {
    /// Empty: "Untitled" and a number.
    pub name: String,
    /// Lengths in `unit`.
    pub width: f64,
    pub height: f64,
    pub unit: Unit,
    pub dpi: f32,
    /// The resolution is shown for a centimeter instead of an inch.
    pub per_cm: bool,
    pub depth: Depth,
    pub mode: NewMode,
    pub fill: Fill,
    pub custom: Rgba8,
    /// The picture goes into an artboard.
    pub artboards: bool,
    pub profile: Profile,
    /// The row of tabs above the presets: Recent, Saved, then the groups.
    pub tab: usize,
    /// The size of the picture on the clipboard.
    pub clipboard: Option<(u32, u32)>,
}

impl Default for NewDocument {
    fn default() -> Self {
        Self {
            name: String::new(),
            width: 1920.0,
            height: 1080.0,
            unit: Unit::Pixels,
            dpi: 72.0,
            per_cm: false,
            depth: Depth::Eight,
            mode: NewMode::Rgb,
            fill: Fill::White,
            custom: WHITE,
            artboards: false,
            profile: photogon_core::cms::working().rgb.clone(),
            tab: 0,
            clipboard: None,
        }
    }
}

impl NewDocument {
    /// A new document with its size written in `unit`.
    pub fn in_unit(unit: Unit) -> Self {
        let mut doc = Self::default();
        doc.change_unit(unit);
        doc
    }

    /// A new document with a preset's size and resolution.
    pub fn from_preset(p: &Preset) -> Self {
        let mut doc = Self::default();
        doc.use_size(p.width, p.height, p.unit, p.dpi);
        doc
    }

    pub fn use_size(&mut self, width: f64, height: f64, unit: Unit, dpi: f32) {
        (self.width, self.height, self.unit, self.dpi) = (width, height, unit, dpi);
    }

    pub fn pixels(&self) -> (u32, u32) {
        let dpi = f64::from(self.dpi);
        let edge = |v: f64| self.unit.to_pixels(v, dpi).min(MAX_EDGE);
        (edge(self.width), edge(self.height))
    }

    /// Switches unit, keeping the pixel size the same.
    pub(super) fn change_unit(&mut self, unit: Unit) {
        let (w, h) = self.pixels();
        let dpi = f64::from(self.dpi);
        (self.width, self.height) = (unit.from_pixels(w, dpi), unit.from_pixels(h, dpi));
        self.unit = unit;
    }

    /// Lays the page on its side, or stands it up.
    pub fn turn(&mut self, wide: bool) {
        if (self.width > self.height) != wide {
            std::mem::swap(&mut self.width, &mut self.height);
        }
    }

    pub(super) fn saved(&self, name: String) -> SavedSize {
        SavedSize {
            name,
            width: self.width,
            height: self.height,
            unit: self.unit,
            dpi: self.dpi,
        }
    }

    /// The document, made with the current foreground and background colors.
    pub fn create(&self, colors: [Rgba8; 2]) -> Document {
        self.build(colors).0
    }

    /// The document, and a note if the color mode could not be set.
    pub(super) fn build(&self, [foreground, back]: [Rgba8; 2]) -> (Document, Option<String>) {
        let background = match self.fill {
            Fill::White => Some(WHITE),
            Fill::Black => Some(BLACK),
            Fill::Foreground => Some(foreground),
            Fill::Background => Some(back),
            Fill::Custom => Some(self.custom),
            Fill::Transparent => None,
        };
        let (w, h) = self.pixels();
        let mut doc = Document::new(w, h, background);
        doc.set_depth(self.depth);
        doc.info.dpi = self.dpi;
        // Nothing is in it yet, so the numbers only get their meaning.
        let _ = doc.tag_profile(&self.profile);
        let note = self
            .mode
            .request()
            .and_then(|request| doc.convert_mode(&request).err())
            .map(|error| format!("The color mode was not set: {error}."));
        if self.artboards {
            let ids = doc.root().to_vec();
            doc.artboard_from_layers(&ids);
        } else if background.is_some() {
            // Made with a color, it starts with a Background layer.
            doc.make_bottom_background();
        }
        (doc, note)
    }
}
