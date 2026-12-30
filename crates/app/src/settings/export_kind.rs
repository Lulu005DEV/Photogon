//! The file types the Export window offers. Quick Export remembers one.

use photogon_core::io::ExportFormat;
use serde::{Deserialize, Serialize};

use crate::files::Filter;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportKind {
    #[default]
    Png,
    Jpeg,
    Webp,
    Avif,
    Tiff,
    Gif,
    Bmp,
    Tga,
    Pdf,
    Svg,
    Exr,
    Hdr,
    GifAnimated,
    WebpAnimated,
}

impl ExportKind {
    pub const ALL: [Self; 14] = [
        Self::Png,
        Self::Jpeg,
        Self::Webp,
        Self::Avif,
        Self::Tiff,
        Self::Gif,
        Self::Bmp,
        Self::Tga,
        Self::Pdf,
        Self::Svg,
        Self::Exr,
        Self::Hdr,
        Self::GifAnimated,
        Self::WebpAnimated,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Webp => "WebP",
            Self::Avif => "AVIF (untested)",
            Self::Tiff => "TIFF",
            Self::Gif => "GIF",
            Self::Bmp => "BMP",
            Self::Tga => "TGA",
            Self::Pdf => "PDF (one page)",
            Self::Svg => "SVG",
            Self::Exr => "OpenEXR",
            Self::Hdr => "Radiance HDR",
            Self::GifAnimated => "Animated GIF",
            Self::WebpAnimated => "Animated WebP",
        }
    }

    /// True when the quality slider means something for this type.
    pub fn has_quality(self, lossless: bool) -> bool {
        match self {
            Self::Jpeg | Self::Avif => true,
            Self::Webp | Self::WebpAnimated => !lossless,
            _ => false,
        }
    }

    /// WebP in either form, which can be lossless.
    pub fn is_webp(self) -> bool {
        matches!(self, Self::Webp | Self::WebpAnimated)
    }

    /// Writes every frame of the timeline.
    pub fn is_animated(self) -> bool {
        matches!(self, Self::GifAnimated | Self::WebpAnimated)
    }

    /// True when EXIF, XMP and IPTC can be written to this type.
    pub fn keeps_metadata(self) -> bool {
        matches!(self, Self::Png | Self::Jpeg | Self::Tiff)
    }

    /// Whether see-through pixels can be kept, or left out.
    pub fn keeps_transparency(self) -> bool {
        !matches!(
            self,
            Self::Jpeg | Self::Hdr | Self::Pdf | Self::Svg | Self::GifAnimated | Self::WebpAnimated
        )
    }

    /// Whether the picture is made anew on the way out, so that its colors
    /// can be converted.
    pub fn converts(self) -> bool {
        !matches!(
            self,
            Self::Svg | Self::Exr | Self::Hdr | Self::GifAnimated | Self::WebpAnimated
        )
    }

    pub fn format(self, quality: u8, lossless: bool) -> ExportFormat {
        match self {
            Self::Png => ExportFormat::Png,
            Self::Jpeg => ExportFormat::Jpeg(quality),
            Self::Webp if lossless => ExportFormat::WebpLossless,
            Self::Webp => ExportFormat::WebpLossy(f32::from(quality)),
            Self::WebpAnimated if lossless => ExportFormat::WebpAnimatedLossless,
            Self::WebpAnimated => ExportFormat::WebpAnimatedLossy(f32::from(quality)),
            Self::GifAnimated => ExportFormat::GifAnimated,
            Self::Avif => ExportFormat::Avif(quality),
            Self::Tiff => ExportFormat::Tiff,
            Self::Gif => ExportFormat::Gif,
            Self::Bmp => ExportFormat::Bmp,
            Self::Tga => ExportFormat::Tga,
            Self::Pdf => ExportFormat::Pdf,
            Self::Svg => ExportFormat::Svg,
            Self::Exr => ExportFormat::Exr,
            Self::Hdr => ExportFormat::Hdr,
        }
    }

    /// The entry in a Save dialog's type list.
    pub fn filter(self) -> Filter {
        match self {
            Self::Png => ("PNG image", &["png"]),
            Self::Jpeg => ("JPEG image", &["jpg", "jpeg"]),
            Self::Webp => ("WebP image", &["webp"]),
            Self::Avif => ("AVIF image (untested)", &["avif"]),
            Self::Tiff => ("TIFF image", &["tif", "tiff"]),
            Self::Gif => ("GIF image", &["gif"]),
            Self::Bmp => ("BMP image", &["bmp"]),
            Self::Tga => ("TGA image", &["tga"]),
            Self::Pdf => ("PDF document", &["pdf"]),
            Self::Svg => ("SVG image", &["svg"]),
            Self::Exr => ("OpenEXR image", &["exr"]),
            Self::Hdr => ("Radiance HDR image", &["hdr"]),
            Self::GifAnimated => ("Animated GIF", &["gif"]),
            Self::WebpAnimated => ("Animated WebP", &["webp"]),
        }
    }

    /// A line about what the type does with the picture.
    pub fn note(self) -> Option<&'static str> {
        match self {
            Self::Png => Some("PNG keeps 8 or 16 bits per channel."),
            Self::Jpeg => Some("JPEG has no transparency: empty areas become white."),
            Self::Avif => Some("AVIF is written without a color profile (converted to sRGB)."),
            Self::Tiff => Some("TIFF keeps the document's bit depth."),
            Self::Gif => Some("GIF has 256 colors and no partial transparency."),
            Self::Bmp => Some("BMP keeps transparency, but many programs ignore it."),
            Self::Pdf => Some("The page holds the flattened picture as an image."),
            Self::Svg => Some("Shape layers stay vectors; other layers become one picture."),
            Self::Exr => Some("OpenEXR is 32-bit linear light."),
            Self::Hdr => Some("Radiance HDR is 32-bit linear light with no transparency."),
            Self::GifAnimated => Some(
                "Every frame of the timeline, at most 256 colors in each and no partial \
                 transparency.",
            ),
            Self::WebpAnimated => Some("Every frame of the timeline."),
            Self::Webp | Self::Tga => None,
        }
    }
}

/// What the Quick Export command writes: one file, next to the document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickExport {
    pub kind: ExportKind,
    pub quality: u8,
    pub lossless: bool,
    /// Ask for the file name every time instead of writing next to the
    /// document.
    pub ask: bool,
}

impl Default for QuickExport {
    fn default() -> Self {
        Self {
            kind: ExportKind::Png,
            quality: 90,
            lossless: false,
            ask: false,
        }
    }
}

impl QuickExport {
    pub fn format(&self) -> ExportFormat {
        self.kind.format(self.quality, self.lossless)
    }
}
