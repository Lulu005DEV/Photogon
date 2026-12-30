//! Writing PNG files at 8 or 16 bits, or with a palette.

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, ImageError};

use super::IoError;
use super::embed::Embed;
use super::meta::png as png_meta;
use super::options::{Options, PngLevel};
use crate::composite::{flatten, flatten_px};
use crate::depth::{Depth, Px};
use crate::doc::Document;
use crate::mode::{ColorMode, Palette, dither};

/// Native-endian bytes of 16-bit samples, as the image encoders expect.
fn u16_bytes(pixels: &[Px]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixels.len() * 8);
    for p in pixels {
        for c in p {
            let v = (c.clamp(0.0, 1.0) * 65535.0 + 0.5) as u16;
            out.extend_from_slice(&v.to_ne_bytes());
        }
    }
    out
}

fn level(l: PngLevel) -> CompressionType {
    match l {
        PngLevel::Fast => CompressionType::Fast,
        PngLevel::Medium => CompressionType::Default,
        PngLevel::Small => CompressionType::Best,
    }
}

/// A 32-bit document is written at 16 bits.
pub(super) fn png(doc: &Document, embed: &Embed, o: &Options) -> Result<Vec<u8>, IoError> {
    if o.smaller {
        return indexed(doc, embed, o);
    }
    let (w, h) = (doc.width, doc.height);
    let mut out = Vec::new();
    let mut encoder = PngEncoder::new_with_quality(&mut out, level(o.png), FilterType::Adaptive);
    if let Some(icc) = embed.icc {
        encoder
            .set_icc_profile(icc.to_vec())
            .map_err(ImageError::Unsupported)?;
    }
    if !embed.exif.is_empty() {
        encoder
            .set_exif_metadata(embed.exif.to_vec())
            .map_err(ImageError::Unsupported)?;
    }
    if matches!(doc.info.mode, ColorMode::Gray | ColorMode::Bitmap) {
        // One value for each pixel, and how much of it there is.
        if doc.depth == Depth::Eight {
            let two: Vec<u8> = flatten(doc).iter().flat_map(|p| [p[0], p[3]]).collect();
            encoder.write_image(&two, w, h, ExtendedColorType::La8)?;
        } else {
            let two = |p: &[u8]| [p[0], p[1], p[6], p[7]];
            let bytes = u16_bytes(&flatten_px(doc));
            let bytes: Vec<u8> = bytes.chunks_exact(8).flat_map(two).collect();
            encoder.write_image(&bytes, w, h, ExtendedColorType::La16)?;
        }
    } else if doc.depth == Depth::Eight {
        let pixels = flatten(doc);
        if o.transparency {
            encoder.write_image(pixels.as_flattened(), w, h, ExtendedColorType::Rgba8)?;
        } else {
            let rgb: Vec<u8> = pixels.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
            encoder.write_image(&rgb, w, h, ExtendedColorType::Rgb8)?;
        }
    } else {
        let bytes = u16_bytes(&flatten_px(doc));
        encoder.write_image(&bytes, w, h, ExtendedColorType::Rgba16)?;
    }
    Ok(png_meta::inject(out, embed.dpi, embed.xmp))
}

/// The picture in a palette, and for each pixel its place in it. The last
/// place is for see-through pixels, if there are any.
pub(super) struct Indexed {
    pub colors: Vec<[u8; 3]>,
    pub at: Vec<u8>,
    pub empty: Option<u8>,
}

pub(super) fn in_palette(doc: &Document, colors: u16, spread: bool) -> Indexed {
    let mut pixels = flatten_px(doc);
    let holes = pixels.iter().any(|p| p[3] < 0.5);
    let most = usize::from(colors.clamp(2, 256)) - usize::from(holes);
    let palette = Palette::adaptive(&pixels, most.max(1));
    dither::indexed(&mut pixels, doc.width as usize, &palette, spread);
    let mut place = std::collections::HashMap::new();
    for (i, c) in palette.colors().iter().enumerate() {
        place.entry(*c).or_insert(i as u8);
    }
    let empty = holes.then(|| palette.len().min(255) as u8);
    let at = pixels
        .iter()
        .map(|p| {
            if p[3] < 0.5 {
                return empty.unwrap_or(0);
            }
            let c = [p[0], p[1], p[2]].map(|v| (v * 255.0 + 0.5) as u8);
            place.get(&c).copied().unwrap_or(0)
        })
        .collect();
    let mut colors = palette.colors().to_vec();
    if empty.is_some() {
        colors.push([0, 0, 0]);
    }
    Indexed { colors, at, empty }
}

fn indexed(doc: &Document, embed: &Embed, o: &Options) -> Result<Vec<u8>, IoError> {
    let fail = |e: png::EncodingError| {
        IoError::Image(ImageError::Encoding(image::error::EncodingError::new(
            image::error::ImageFormatHint::Exact(image::ImageFormat::Png),
            e.to_string(),
        )))
    };
    let made = in_palette(doc, o.colors, o.dither);
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, doc.width, doc.height);
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_palette(made.colors.as_flattened().to_vec());
    if let Some(empty) = made.empty {
        let mut alpha = vec![255u8; usize::from(empty)];
        alpha.push(0);
        encoder.set_trns(alpha);
    }
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().map_err(fail)?;
    writer.write_image_data(&made.at).map_err(fail)?;
    writer.finish().map_err(fail)?;
    Ok(png_meta::inject(out, embed.dpi, embed.xmp))
}
