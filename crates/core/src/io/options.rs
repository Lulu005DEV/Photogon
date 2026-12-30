//! How a flat file is written: what goes in besides the pixels, and the
//! choices each format has.

use serde::{Deserialize, Serialize};

use super::Resize;
use crate::color::Rgba8;
use crate::transform::Method;

/// How JPEG data is laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum JpegStyle {
    /// The usual tables; every program reads it.
    #[default]
    Standard,
    /// Tables made for the picture: a little smaller.
    Optimized,
    /// Comes into view in a few passes, from coarse to fine.
    Progressive,
}

/// How much time PNG compression takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PngLevel {
    /// The biggest file.
    Fast,
    #[default]
    Medium,
    /// The smallest file.
    Small,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TiffPacking {
    #[default]
    None,
    Lzw,
    Zip,
}

/// Which photo metadata (EXIF, XMP, IPTC) is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetaKeep {
    #[default]
    All,
    /// Who made it, whose it is and how to reach them.
    Contact,
    None,
}

impl From<bool> for MetaKeep {
    fn from(keep: bool) -> Self {
        if keep { Self::All } else { Self::None }
    }
}

/// Everything about an export except its format and quality.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    /// Resolution is always written.
    pub metadata: MetaKeep,
    /// The size the file is written at; the document keeps its own.
    pub resize: Resize,
    pub method: Method,
    /// The canvas around the resized picture, which stays in its middle.
    pub canvas: Option<(u32, u32)>,
    /// Off: the picture is laid on `matte`.
    pub transparency: bool,
    pub matte: Rgba8,
    /// Convert the colors to sRGB first.
    pub srgb: bool,
    /// Write the color profile into the file.
    pub profile: bool,
    pub jpeg: JpegStyle,
    pub png: PngLevel,
    /// PNG with a palette of at most 256 colors.
    pub smaller: bool,
    /// The most colors a palette may have, for GIF and `smaller`.
    pub colors: u16,
    pub dither: bool,
    pub tiff: TiffPacking,
    pub pdf: PdfPage,
    /// Keep the layers in a TIFF, for Photogon to read.
    pub tiff_layers: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            metadata: MetaKeep::All,
            resize: Resize::Original,
            method: Method::Automatic,
            canvas: None,
            transparency: true,
            matte: [255; 4],
            srgb: false,
            profile: true,
            jpeg: JpegStyle::Standard,
            png: PngLevel::Medium,
            smaller: false,
            colors: 256,
            dither: false,
            tiff: TiffPacking::None,
            pdf: PdfPage::default(),
            tiff_layers: false,
        }
    }
}

/// What a printer wants around the picture of a PDF.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PdfPage {
    /// PDF/X-4: the file names the press its colors are for.
    pub x4: bool,
    /// How much of the picture on every side is cut off, in millimeters.
    pub bleed: f32,
    /// Lines beside the picture that show where to cut.
    pub crop_marks: bool,
}

/// The JPEG quality from 1 to 100 for Photoshop's scale of 0 to 12.
pub fn quality_of(twelve: u8) -> u8 {
    const Q: [u8; 13] = [12, 20, 28, 37, 46, 55, 64, 72, 80, 87, 92, 96, 100];
    Q[usize::from(twelve.min(12))]
}

/// The step on the scale of 0 to 12 nearest to a quality from 1 to 100.
pub fn twelve_of(quality: u8) -> u8 {
    (0..=12)
        .min_by_key(|&t| quality_of(t).abs_diff(quality))
        .unwrap_or(8)
}
