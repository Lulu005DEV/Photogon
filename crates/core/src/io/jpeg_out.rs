//! Writing JPEG files: standard or tuned tables, or progressive; in color,
//! gray or CMYK.

use jpeg_encoder::{ColorType, Encoder, EncodingError, PixelDensity, SamplingFactor};

use super::IoError;
use super::embed::Embed;
use super::meta::jpeg as meta;
use super::options::JpegStyle;
use super::plates::{self, Way};
use crate::color::Rgba8;
use crate::composite::flatten;
use crate::doc::Document;
use crate::mode::ColorMode;

fn fail(e: EncodingError) -> IoError {
    IoError::Image(image::ImageError::Encoding(
        image::error::EncodingError::new(
            image::error::ImageFormatHint::Exact(image::ImageFormat::Jpeg),
            e.to_string(),
        ),
    ))
}

/// JPEG has no transparency, so the picture goes on `matte`.
fn on_matte(pixels: &[Rgba8], matte: Rgba8) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(pixels.len() * 3);
    for p in pixels {
        let a = u32::from(p[3]);
        for (c, m) in p[..3].iter().zip(matte) {
            rgb.push(((u32::from(*c) * a + u32::from(m) * (255 - a) + 127) / 255) as u8);
        }
    }
    rgb
}

/// Amounts of the four inks, on `matte`.
fn inks(doc: &Document, matte: Rgba8) -> Vec<u8> {
    let mut all = plates::of_picture(doc);
    if doc.background().is_some() {
        return plates::samples(doc, &all, 1, Way::Amount);
    }
    all.push(plates::coverage());
    let m = doc.own().ink([matte[0], matte[1], matte[2], 255]);
    let m = [m[0], m[1], m[2], m[4]].map(|v| ((1.0 - v) * 255.0 + 0.5) as u32);
    let mut out = Vec::new();
    for p in plates::samples(doc, &all, 1, Way::Amount).chunks_exact(5) {
        let a = u32::from(p[4]);
        out.extend((0..4).map(|k| ((u32::from(p[k]) * a + m[k] * (255 - a) + 127) / 255) as u8));
    }
    out
}

/// The samples and what they are.
fn samples(doc: &Document, matte: Rgba8) -> (Vec<u8>, ColorType) {
    match doc.info.mode {
        // The transform of three inks into one of light and two of color is
        // what Photoshop writes too.
        ColorMode::Cmyk => (inks(doc, matte), ColorType::CmykAsYcck),
        ColorMode::Gray | ColorMode::Bitmap => {
            let [r, g, b, _] = matte.map(u32::from);
            let gray = ((r * 299 + g * 587 + b * 114 + 500) / 1000) as u8;
            let rgb = on_matte(&flatten(doc), [gray, gray, gray, 255]);
            (rgb.chunks_exact(3).map(|p| p[0]).collect(), ColorType::Luma)
        }
        _ => (on_matte(&flatten(doc), matte), ColorType::Rgb),
    }
}

pub(super) fn jpeg(
    doc: &Document,
    embed: &Embed,
    quality: u8,
    style: JpegStyle,
    matte: Rgba8,
) -> Result<(Vec<u8>, Vec<String>), IoError> {
    let (Ok(w), Ok(h)) = (u16::try_from(doc.width), u16::try_from(doc.height)) else {
        return Err(IoError::Unsupported(
            "JPEG is limited to 65535 pixels per side".into(),
        ));
    };
    let (data, kind) = samples(doc, matte);
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, quality.clamp(1, 100));
    let dpi = embed.dpi.round().clamp(1.0, 65535.0) as u16;
    encoder.set_density(PixelDensity::dpi(dpi));
    // Full color detail at high quality, as other editors do.
    if quality >= 72 {
        encoder.set_sampling_factor(SamplingFactor::F_1_1);
    }
    match style {
        JpegStyle::Standard => {}
        JpegStyle::Optimized => encoder.set_optimized_huffman_tables(true),
        JpegStyle::Progressive => {
            encoder.set_progressive(true);
            encoder.set_optimized_huffman_tables(true);
        }
    }
    let mut notes = Vec::new();
    if !embed.exif.is_empty() && encoder.add_exif_metadata(embed.exif).is_err() {
        notes.push("The EXIF data is too large for a JPEG and was not saved.".into());
    }
    if let Some(icc) = embed.icc {
        encoder.add_icc_profile(icc).map_err(fail)?;
    }
    encoder.encode(&data, w, h, kind).map_err(fail)?;
    let (out, more) = meta::inject(out, embed.xmp, embed.iptc, embed.paths);
    notes.extend(more);
    Ok((out, notes))
}
