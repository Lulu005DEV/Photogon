//! Flattened export, using the same compositor as the screen.

use std::path::Path;

use super::embed::{Embed, Made};
use super::options::Options;
use super::{
    IoError, anim_out, avif_out, deep, flat, jpeg_out, pdf_out, png_out, prepare, svg_out,
    tiff_out, write_atomic,
};
use crate::color::Rgba8;
use crate::composite::flatten;
use crate::doc::Document;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ExportFormat {
    /// 8 bits, or 16 bits for a 16 or 32-bit document.
    Png,
    /// At the document's depth (32-bit documents as linear light).
    Tiff,
    /// 32-bit linear light.
    Exr,
    /// 32-bit linear light without transparency.
    Hdr,
    /// Quality 1 to 100.
    Jpeg(u8),
    /// Quality 0 to 100.
    WebpLossy(f32),
    WebpLossless,
    /// One still picture of at most 256 colours.
    Gif,
    /// 32 bits with an alpha channel.
    Bmp,
    /// 32 bits with an alpha channel, run-length compressed.
    Tga,
    /// Quality 1 to 100.
    Avif(u8),
    /// One page that holds the flattened picture.
    Pdf,
    /// Shape layers as vectors, the rest as one embedded picture.
    Svg,
    /// Every frame of the timeline, at most 256 colours in each.
    GifAnimated,
    /// Every frame of the timeline. Quality 0 to 100.
    WebpAnimatedLossy(f32),
    WebpAnimatedLossless,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Tiff => "tif",
            Self::Exr => "exr",
            Self::Hdr => "hdr",
            Self::Jpeg(_) => "jpg",
            Self::WebpLossy(_)
            | Self::WebpLossless
            | Self::WebpAnimatedLossy(_)
            | Self::WebpAnimatedLossless => "webp",
            Self::Gif | Self::GifAnimated => "gif",
            Self::Bmp => "bmp",
            Self::Tga => "tga",
            Self::Avif(_) => "avif",
            Self::Pdf => "pdf",
            Self::Svg => "svg",
        }
    }
}

/// Encodes the flattened document with the default options.
pub fn encode(doc: &Document, format: ExportFormat) -> Result<Vec<u8>, IoError> {
    Ok(build(doc, format, Options::default())?.0)
}

/// The file's bytes and notes from the encoders themselves.
fn build(
    whole: &Document,
    format: ExportFormat,
    options: Options,
) -> Result<(Vec<u8>, Vec<String>), IoError> {
    let doc = whole;
    let (width, height) = options.resize.size(doc.width, doc.height);
    if format == ExportFormat::Svg {
        // Vectors scale without resampling; only the shown size changes.
        return svg_out::svg(doc, (width, height));
    }
    // Each frame is resized as it is drawn, because the frames differ in what
    // they show and not only in size.
    match format {
        ExportFormat::GifAnimated => return anim_out::gif(doc, (width, height)),
        ExportFormat::WebpAnimatedLossy(q) => {
            return anim_out::webp(doc, (width, height), Some(q));
        }
        ExportFormat::WebpAnimatedLossless => return anim_out::webp(doc, (width, height), None),
        _ => {}
    }
    let made = prepare::picture(doc, format, &options)?;
    let doc = made.as_ref();
    let mut kept = Made::default();
    let embed = Embed::of(doc, &options, &mut kept);
    let none = Vec::new;
    match format {
        ExportFormat::Png => return Ok((png_out::png(doc, &embed, &options)?, none())),
        ExportFormat::Tiff => return tiff_out::tiff(whole, doc, &embed, &options),
        ExportFormat::Exr => return Ok((deep::exr(doc)?, none())),
        ExportFormat::Hdr => return Ok((deep::hdr(doc)?, none())),
        ExportFormat::Gif => return Ok((flat::gif(doc, &options)?, none())),
        ExportFormat::Bmp => return Ok((flat::bmp(doc, &embed)?, none())),
        ExportFormat::Tga => return Ok((flat::tga(doc)?, none())),
        ExportFormat::Jpeg(quality) => {
            return jpeg_out::jpeg(doc, &embed, quality, options.jpeg, options.matte);
        }
        ExportFormat::Avif(quality) => return avif_out::avif(doc, &embed, quality),
        ExportFormat::Pdf => return pdf_out::pdf(doc, &embed, options.pdf),
        _ => {}
    }
    let pixels = flatten(doc);
    let (w, h) = (doc.width, doc.height);
    let mut out = Vec::new();
    match format {
        ExportFormat::WebpLossy(_) | ExportFormat::WebpLossless => {
            // WebP itself cannot hold images larger than this.
            if w > 16_383 || h > 16_383 {
                return Err(IoError::Unsupported(
                    "WebP is limited to 16383 pixels per side".into(),
                ));
            }
            let encoder = webp::Encoder::from_rgba(pixels.as_flattened(), w, h);
            let memory = match format {
                ExportFormat::WebpLossy(q) => encoder.encode(q.clamp(0.0, 100.0)),
                _ => encoder.encode_lossless(),
            };
            out.extend_from_slice(&memory);
        }
        _ => {}
    }
    Ok((out, none()))
}

/// How many bytes the file would have, worked out by encoding it without
/// writing anything. Slow for big pictures and slow formats (AVIF).
pub fn encoded_size(
    doc: &Document,
    format: ExportFormat,
    options: Options,
) -> Result<usize, IoError> {
    Ok(build(doc, format, options)?.0.len())
}

/// What a file would look like when it is opened again.
#[derive(Clone, Debug)]
pub struct Rendered {
    /// The size of the file.
    pub bytes: usize,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<Rgba8>,
}

/// Encodes the document and reads the result back, for a preview. Formats
/// that only this program's other readers know (AVIF, PDF, SVG and the deep
/// ones) show the picture as it goes in.
pub fn rendered(
    doc: &Document,
    format: ExportFormat,
    options: Options,
) -> Result<Rendered, IoError> {
    let (bytes, _) = build(doc, format, options)?;
    let known = match format {
        ExportFormat::Png => Some(image::ImageFormat::Png),
        ExportFormat::Jpeg(_) => Some(image::ImageFormat::Jpeg),
        ExportFormat::WebpLossy(_) => Some(image::ImageFormat::WebP),
        ExportFormat::Gif => Some(image::ImageFormat::Gif),
        _ => None,
    };
    let back = known.and_then(|f| image::load_from_memory_with_format(&bytes, f).ok());
    let (width, height, pixels) = match back {
        Some(image) => {
            let image = image.to_rgba8();
            let (w, h) = image.dimensions();
            (w, h, image.pixels().map(|p| p.0).collect())
        }
        None => {
            let made = prepare::picture(doc, format, &options)?;
            (made.width, made.height, flatten(&made))
        }
    };
    Ok(Rendered {
        bytes: bytes.len(),
        width,
        height,
        pixels,
    })
}

/// Writes an export and returns notes about anything the format cannot hold.
pub fn export(doc: &Document, path: &Path, format: ExportFormat) -> Result<Vec<String>, IoError> {
    export_with(doc, path, format, Options::default())
}

pub fn export_with(
    doc: &Document,
    path: &Path,
    format: ExportFormat,
    options: Options,
) -> Result<Vec<String>, IoError> {
    let (bytes, mut notes) = build(doc, format, options)?;
    write_atomic(path, &bytes)?;
    notes.extend(super::notes::for_export(doc, format, options));
    Ok(notes)
}
