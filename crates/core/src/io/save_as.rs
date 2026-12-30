//! What Save, Save As and Save a Copy write, by the ending of the file, and
//! what a flat format would lose.

use std::path::Path;

use super::options::{JpegStyle, Options, quality_of};
use super::prepare::{keeps, see_through};
use super::{ExportFormat, IoError, export_with, extension, save};
use crate::depth::Depth;
use crate::doc::{Document, LayerKind};
use crate::mode::ColorMode;

/// The kinds of file a picture can be saved as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveKind {
    Project,
    Psd,
    Psb,
    Tiff,
    Png,
    Jpeg,
    Bmp,
    Gif,
    Webp,
    Tga,
    Exr,
    Hdr,
    Avif,
    Pdf,
}

impl SaveKind {
    pub const ALL: [Self; 14] = [
        Self::Project,
        Self::Psd,
        Self::Psb,
        Self::Tiff,
        Self::Bmp,
        Self::Gif,
        Self::Jpeg,
        Self::Png,
        Self::Webp,
        Self::Avif,
        Self::Tga,
        Self::Exr,
        Self::Hdr,
        Self::Pdf,
    ];

    pub fn of(path: &Path) -> Option<Self> {
        Some(match extension(path).as_str() {
            "photogon" | "lamina" => Self::Project,
            "psd" => Self::Psd,
            "psb" => Self::Psb,
            "tif" | "tiff" => Self::Tiff,
            "png" => Self::Png,
            "jpg" | "jpeg" | "jpe" | "jfif" => Self::Jpeg,
            "bmp" => Self::Bmp,
            "gif" => Self::Gif,
            "webp" => Self::Webp,
            "tga" => Self::Tga,
            "exr" => Self::Exr,
            "hdr" => Self::Hdr,
            "avif" => Self::Avif,
            "pdf" => Self::Pdf,
            _ => return None,
        })
    }

    /// Its name in a file dialog, and the endings it goes by.
    pub fn filter(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Project => ("Photogon project", &["photogon"]),
            Self::Psd => ("Photoshop", &["psd"]),
            Self::Psb => ("Photoshop large document (untested)", &["psb"]),
            Self::Tiff => ("TIFF", &["tif", "tiff"]),
            Self::Png => ("PNG", &["png"]),
            Self::Jpeg => ("JPEG", &["jpg", "jpeg"]),
            Self::Bmp => ("BMP", &["bmp"]),
            Self::Gif => ("GIF", &["gif"]),
            Self::Webp => ("WebP", &["webp"]),
            Self::Tga => ("Targa", &["tga"]),
            Self::Exr => ("OpenEXR", &["exr"]),
            Self::Hdr => ("Radiance HDR", &["hdr"]),
            Self::Avif => ("AVIF", &["avif"]),
            Self::Pdf => ("PDF (one picture)", &["pdf"]),
        }
    }

    /// Layers survive.
    pub fn layered(self) -> bool {
        matches!(self, Self::Project | Self::Psd | Self::Psb | Self::Tiff)
    }

    /// Whether a file of this kind that was opened can be written back.
    pub fn writes_back(self) -> bool {
        !matches!(self, Self::Pdf | Self::Avif | Self::Exr | Self::Hdr)
    }

    /// Whether there is anything to choose before it is written.
    pub fn asks(self) -> bool {
        matches!(
            self,
            Self::Tiff | Self::Png | Self::Jpeg | Self::Webp | Self::Pdf
        )
    }
}

/// A kind with its settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SaveTarget {
    pub kind: SaveKind,
    /// JPEG quality from 0 to 12.
    pub quality: u8,
    /// WebP: from 0 to 100, where 100 loses nothing.
    pub webp: u8,
    pub options: Options,
}

impl SaveTarget {
    pub fn new(kind: SaveKind) -> Self {
        Self {
            kind,
            quality: 8,
            webp: 90,
            options: Options {
                jpeg: JpegStyle::Standard,
                ..Options::default()
            },
        }
    }

    /// The flat format, or `None` for a project, PSD or PSB.
    pub fn format(&self) -> Option<ExportFormat> {
        Some(match self.kind {
            SaveKind::Project | SaveKind::Psd | SaveKind::Psb => return None,
            SaveKind::Tiff => ExportFormat::Tiff,
            SaveKind::Png => ExportFormat::Png,
            SaveKind::Jpeg => ExportFormat::Jpeg(quality_of(self.quality)),
            SaveKind::Bmp => ExportFormat::Bmp,
            SaveKind::Gif => ExportFormat::Gif,
            SaveKind::Webp if self.webp >= 100 => ExportFormat::WebpLossless,
            SaveKind::Webp => ExportFormat::WebpLossy(f32::from(self.webp)),
            SaveKind::Tga => ExportFormat::Tga,
            SaveKind::Exr => ExportFormat::Exr,
            SaveKind::Hdr => ExportFormat::Hdr,
            SaveKind::Avif => ExportFormat::Avif(85),
            SaveKind::Pdf => ExportFormat::Pdf,
        })
    }
}

/// Writes the document and returns what the file could not hold.
pub fn save_target(
    doc: &Document,
    path: &Path,
    target: &SaveTarget,
) -> Result<Vec<String>, IoError> {
    match target.format() {
        None => save(doc, path),
        Some(format) => export_with(doc, path, format, target.options),
    }
}

/// True for one plain layer of pixels with nothing done to it, which is what
/// a flat file holds.
fn one_picture(doc: &Document) -> bool {
    let mut layers = doc.layers();
    let (Some(l), None) = (layers.next(), layers.next()) else {
        return false;
    };
    let p = &l.props;
    let untouched = p.visible
        && p.opacity >= 1.0
        && p.blend == crate::blend::BlendMode::Normal
        && p.effects.is_empty()
        && p.advanced.is_default()
        && l.mask.is_none()
        && p.vector_mask.is_none();
    let (area, canvas) = (l.pixel_bounds(), doc.canvas());
    matches!(p.kind, LayerKind::Raster) && untouched && area.intersect(canvas) == area
}

/// What of the document a flat file of this kind would lose, in words. Empty
/// if saving to it keeps everything.
pub fn would_lose(doc: &Document, kind: SaveKind) -> Vec<&'static str> {
    if matches!(kind, SaveKind::Project | SaveKind::Psd | SaveKind::Psb) {
        return Vec::new();
    }
    let mut lost = Vec::new();
    if !one_picture(doc) && kind != SaveKind::Tiff {
        lost.push("layers");
    }
    if !doc.channels().is_empty() && kind != SaveKind::Tiff {
        lost.push("alpha channels");
    }
    let deep = match kind {
        SaveKind::Png => doc.depth == Depth::Float,
        SaveKind::Tiff | SaveKind::Exr | SaveKind::Hdr => false,
        SaveKind::Pdf => doc.depth == Depth::Float,
        _ => doc.depth != Depth::Eight,
    };
    if deep {
        lost.push("bits per channel");
    }
    let format = SaveTarget::new(kind).format();
    if format.is_some_and(|f| !keeps(&doc.info.mode, f)) {
        lost.extend(match doc.info.mode {
            ColorMode::Cmyk => Some("CMYK color"),
            ColorMode::Lab => Some("Lab color"),
            ColorMode::Multichannel => Some("separate channels"),
            _ => None,
        });
    }
    let solid = matches!(kind, SaveKind::Jpeg | SaveKind::Hdr | SaveKind::Pdf);
    if solid && lost.is_empty() && see_through(doc) {
        lost.push("transparency");
    }
    lost
}
