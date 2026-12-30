//! AVIF import (UNTESTED on Windows and on real-world files), through
//! `heifer`, a pure-Rust reader. Only the AV1 half of that crate is built, so
//! HEIC (HEVC) files are not opened. The picture is converted to sRGB from the
//! file's own colour description; HDR files are tone-mapped for the screen.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use heifer::Options;
use image::{DynamicImage, ImageBuffer};

use super::{IoError, Loaded, decode};
use crate::doc::MAX_EDGE;

/// Pixels read from one file, at most.
const MAX_PIXELS: u64 = 150_000_000;

fn refuse(e: &heifer::Error) -> IoError {
    IoError::Unsupported(format!("the AVIF file could not be read: {e}"))
}

/// The picture in an AVIF file: 8 bits for ordinary files and 16 for files
/// coded at 10 or 12 bits.
pub fn decode_bytes(bytes: &[u8]) -> Result<DynamicImage, IoError> {
    catch_unwind(AssertUnwindSafe(|| read(bytes)))
        .map_err(|_| IoError::Unsupported("the AVIF file could not be decoded".into()))?
}

fn read(bytes: &[u8]) -> Result<DynamicImage, IoError> {
    let options = Options::new().with_max_pixels(MAX_PIXELS);
    let info = heifer::read_info(bytes).map_err(|e| refuse(&e))?;
    if info.width > MAX_EDGE || info.height > MAX_EDGE {
        return Err(IoError::Unsupported(format!(
            "the image is {}×{}; the largest supported edge is {MAX_EDGE}",
            info.width, info.height
        )));
    }
    let unbuildable = || IoError::Unsupported("the picture could not be built".into());
    if info.bit_depth > 8 {
        let image = heifer::decode_srgb_with_options(bytes, &options).map_err(|e| refuse(&e))?;
        // The samples are at the coded depth (0 to 1023 for 10 bits); the
        // document wants the full 16-bit range.
        let top = (1u32 << image.bit_depth.clamp(9, 16)) - 1;
        let data = image
            .data
            .iter()
            .map(|&v| ((u32::from(v).min(top) * 65_535 + top / 2) / top) as u16)
            .collect();
        ImageBuffer::from_raw(image.width, image.height, data)
            .map(DynamicImage::ImageRgba16)
            .ok_or_else(unbuildable)
    } else {
        let image = heifer::decode_srgb_rgba8(bytes, &options).map_err(|e| refuse(&e))?;
        ImageBuffer::from_raw(image.width, image.height, image.data)
            .map(DynamicImage::ImageRgba8)
            .ok_or_else(unbuildable)
    }
}

pub fn load(path: &Path) -> Result<Loaded, IoError> {
    let bytes = std::fs::read(path)?;
    let image = decode_bytes(&bytes)?;
    let name = path
        .file_stem()
        .map_or_else(|| "Layer 1".into(), |s| s.to_string_lossy().into_owned());
    Ok(Loaded {
        before: None,
        doc: decode::document(image, &name, None),
        warnings: Vec::new(),
    })
}
