//! Reading and writing resolution and photo metadata in flat image files.

pub mod contact;
mod crc;
pub mod exif;
pub mod facts;
pub mod jpeg;
pub mod png;
pub mod tiff;

use crate::doc::Metadata;

/// What a file said about resolution and metadata.
#[derive(Debug, Default)]
pub struct Found {
    pub dpi: Option<f32>,
    pub meta: Metadata,
    /// A profile found by reading the tags directly, for formats whose
    /// decoder does not hand it over (TIFF).
    pub icc: Option<Vec<u8>>,
    /// Photoshop's records in a JPEG or TIFF, saved paths among them.
    pub records: Vec<u8>,
    /// Things in the file that could not be read.
    pub notes: Vec<String>,
}

/// Resolutions stored per metre or per centimetre come back a hair off a round
/// number (150 dpi is 5906 pixels per metre, which is 150.01); snap those.
pub fn snap_dpi(dpi: f32) -> f32 {
    let whole = dpi.round();
    if (dpi - whole).abs() < 0.05 {
        whole
    } else {
        dpi
    }
}

/// Reads whatever the file's own tags hold, chosen by extension.
pub fn read(bytes: &[u8], extension: &str) -> Found {
    match extension {
        "png" => png::read(bytes),
        "jpg" | "jpeg" => jpeg::read(bytes),
        "tif" | "tiff" => tiff::read(bytes),
        _ => Found::default(),
    }
}
