//! OpenEXR and Radiance HDR.
//!
//! Floating-point files hold linear light, so Photogon's encoded values are
//! converted back on the way out (see `decode.rs` for the way in).

use std::io::Cursor;

use image::{ExtendedColorType, ImageEncoder};

use super::IoError;
use crate::composite::flatten_px;
use crate::doc::Document;
use crate::transfer::decode_pixel;

fn f32_bytes(samples: impl Iterator<Item = f32>, count: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(count * 4);
    for v in samples {
        out.extend_from_slice(&v.to_ne_bytes());
    }
    out
}

/// OpenEXR, 32-bit float, linear, with colour multiplied by alpha as the
/// format's convention asks.
pub fn exr(doc: &Document) -> Result<Vec<u8>, IoError> {
    let samples = flatten_px(doc).into_iter().map(|p| {
        let l = decode_pixel(p);
        [l[0] * l[3], l[1] * l[3], l[2] * l[3], l[3]]
    });
    let bytes = f32_bytes(
        samples.flatten(),
        doc.width as usize * doc.height as usize * 4,
    );
    let mut out = Cursor::new(Vec::new());
    image::codecs::openexr::OpenExrEncoder::new(&mut out).write_image(
        &bytes,
        doc.width,
        doc.height,
        ExtendedColorType::Rgba32F,
    )?;
    Ok(out.into_inner())
}

/// Radiance HDR: linear RGB without transparency (transparent areas are black).
pub fn hdr(doc: &Document) -> Result<Vec<u8>, IoError> {
    let samples = flatten_px(doc).into_iter().flat_map(|p| {
        let l = decode_pixel(p);
        [l[0] * l[3], l[1] * l[3], l[2] * l[3]]
    });
    let bytes = f32_bytes(samples, doc.width as usize * doc.height as usize * 3);
    let mut out = Vec::new();
    image::codecs::hdr::HdrEncoder::new(&mut out).write_image(
        &bytes,
        doc.width,
        doc.height,
        ExtendedColorType::Rgb32F,
    )?;
    Ok(out)
}
