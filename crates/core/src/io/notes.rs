//! What an export format could not keep, said in words for the user.

use super::export::ExportFormat;
use super::options::{MetaKeep, Options};
use super::prepare::keeps;
use crate::cms::Profile;
use crate::depth::Depth;
use crate::doc::Document;
use crate::mode::ColorMode;

pub fn for_export(doc: &Document, format: ExportFormat, options: Options) -> Vec<String> {
    let mut notes = Vec::new();
    let eight_bit = matches!(
        format,
        ExportFormat::Jpeg(_)
            | ExportFormat::WebpLossy(_)
            | ExportFormat::WebpLossless
            | ExportFormat::Gif
            | ExportFormat::GifAnimated
            | ExportFormat::WebpAnimatedLossy(_)
            | ExportFormat::WebpAnimatedLossless
            | ExportFormat::Bmp
            | ExportFormat::Tga
            | ExportFormat::Avif(_)
            | ExportFormat::Svg
    );
    notes.extend(
        match format {
            ExportFormat::Jpeg(_) => {
                Some("JPEG has no transparency; empty areas were filled with white.")
            }
            ExportFormat::Gif => Some(
                "GIF keeps at most 256 colors and no partial transparency: pixels \
             more than half see-through became empty and the rest solid.",
            ),
            ExportFormat::Bmp => Some(
                "BMP files here store transparency in a fourth channel that many programs ignore.",
            ),
            ExportFormat::Hdr => Some("Radiance HDR has no transparency; empty areas are black."),
            ExportFormat::Pdf => Some(
                "The PDF page holds the flattened picture as an image; layers, text and shapes \
             are not kept as live objects.",
            ),
            _ => None,
        }
        .map(String::from),
    );
    if eight_bit && doc.depth != Depth::Eight {
        notes.push(format!(
            "This format is 8 bits per channel; the {}-bit picture was reduced.",
            doc.depth.bits()
        ));
    }
    let name = match format {
        ExportFormat::Png => Some("PNG"),
        ExportFormat::Pdf => Some("PDF"),
        _ => None,
    };
    if let Some(name) = name.filter(|_| doc.depth == Depth::Float) {
        notes.push(format!(
            "{name} holds 16 bits; 32-bit values above white were clamped."
        ));
    }
    let meta = options.metadata == MetaKeep::All && !doc.info.meta.is_empty();
    let lost = match format {
        ExportFormat::WebpLossy(_)
        | ExportFormat::WebpLossless
        | ExportFormat::WebpAnimatedLossy(_)
        | ExportFormat::WebpAnimatedLossless => Some("WebP"),
        ExportFormat::Exr => Some("OpenEXR"),
        ExportFormat::Hdr => Some("Radiance HDR"),
        ExportFormat::Gif | ExportFormat::GifAnimated => Some("GIF"),
        ExportFormat::Bmp => Some("BMP"),
        ExportFormat::Tga => Some("TGA"),
        _ => None,
    }
    .filter(|_| meta || doc.info.icc.is_some())
    .map(|name| format!("{name} files here do not keep photo metadata or a color profile."))
    .or_else(|| {
        (format == ExportFormat::Tiff
            && options.metadata == MetaKeep::All
            && !doc.info.meta.exif.is_empty())
        .then(|| "EXIF is not written to TIFF files; XMP and IPTC are.".into())
    })
    .or_else(|| {
        let name = match format {
            ExportFormat::Avif(_) => "AVIF",
            ExportFormat::Pdf => "PDF",
            ExportFormat::Svg => "SVG",
            _ => return None,
        };
        meta.then(|| format!("{name} files here do not keep photo metadata."))
    });
    notes.extend(lost);
    if format == ExportFormat::Svg && has_other_profile(doc) {
        notes.push("SVG has no color profile; its colors are read as sRGB.".into());
    }
    if !options.srgb {
        notes.extend(mode_note(&doc.info.mode, format));
    }
    notes
}

/// True when the document has a profile that is not sRGB.
fn has_other_profile(doc: &Document) -> bool {
    doc.info
        .icc
        .as_deref()
        .and_then(|bytes| Profile::parse(bytes).ok())
        .is_some_and(|profile| !profile.is_srgb())
}

/// What is said about a picture whose own numbers the file does not hold.
fn mode_note(mode: &ColorMode, format: ExportFormat) -> Option<String> {
    if keeps(mode, format) {
        return None;
    }
    let text = match mode {
        ColorMode::Rgb => return None,
        ColorMode::Gray | ColorMode::Bitmap => "as RGB with equal channels",
        ColorMode::Indexed(_) => "as RGB limited to its color table, not as an indexed file",
        ColorMode::Duotone(_) => "as the colored RGB picture; the ink settings are not stored",
        ColorMode::Lab => "as the RGB picture it shows; TIFF and PDF keep Lab values",
        ColorMode::Cmyk => "as the RGB picture it shows; TIFF, PDF and JPEG keep the inks",
        ColorMode::Multichannel => "as the RGB picture it shows; TIFF and PDF keep the channels",
    };
    Some(format!("{} is written {text}.", mode.label()))
}
