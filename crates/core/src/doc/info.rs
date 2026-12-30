//! Document facts that are not pixels: print resolution, photo metadata and
//! the colour profile. They travel through undo as one value.

use std::sync::Arc;

use crate::mode::ColorMode;
use crate::space::Typed;
use crate::tile::Sheet;

/// Resolution given to a picture that does not say.
pub const DEFAULT_DPI: f32 = 72.0;

/// Metadata blocks kept as the file had them, so nothing is reinterpreted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    /// EXIF as a TIFF-structured block (it starts with `II*\0` or `MM\0*`).
    pub exif: Vec<u8>,
    /// An XMP packet (XML text).
    pub xmp: Vec<u8>,
    /// IPTC-IIM records.
    pub iptc: Vec<u8>,
}

impl Metadata {
    pub fn is_empty(&self) -> bool {
        self.exif.is_empty() && self.xmp.is_empty() && self.iptc.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DocInfo {
    /// Pixels per inch, the same across and down.
    pub dpi: f32,
    pub meta: Arc<Metadata>,
    /// The ICC profile the pixels are in, as the file carried it. `None`
    /// means untagged, which is treated as sRGB.
    pub icc: Option<Arc<Vec<u8>>>,
    /// How the pixels are interpreted and kept in range.
    pub mode: ColorMode,
    /// 32-bit pictures: the values are linear light, as in Photoshop. Projects
    /// from before 0.3.4 hold encoded values and keep them until told to.
    pub linear: bool,
    /// Colors in the settings that were picked as the picture's own values.
    pub typed: Arc<Typed>,
    /// Set only while work that knows four numbers looks at one sheet of a
    /// CMYK picture (`Document::on_sheets`).
    pub sheet: Option<Sheet>,
}

impl Default for DocInfo {
    fn default() -> Self {
        Self {
            dpi: DEFAULT_DPI,
            meta: Arc::default(),
            icc: None,
            mode: ColorMode::Rgb,
            linear: false,
            typed: Arc::default(),
            sheet: None,
        }
    }
}

impl DocInfo {
    /// A resolution that can be stored: finite and between 1 and 100,000.
    pub fn clean_dpi(dpi: f32) -> f32 {
        if dpi.is_finite() {
            dpi.clamp(1.0, 100_000.0)
        } else {
            DEFAULT_DPI
        }
    }
}
