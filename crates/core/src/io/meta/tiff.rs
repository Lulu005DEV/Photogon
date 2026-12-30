//! Resolution, XMP and IPTC in TIFF tags.

use std::io::Cursor;

use tiff::decoder::{Decoder, ifd::Value};
use tiff::tags::Tag;

use super::Found;
use crate::io::psd::{self, in_tiff::Sheet};
use crate::io::tiff_out::{IPTC, LAYERS, PROFILE, PROJECT, RESOURCES, XMP};
use crate::io::tiff_tags::bytes_of;
use crate::io::{IoError, Loaded};

/// The project file a layered TIFF from Photogon carries.
pub fn project(bytes: &[u8]) -> Option<&[u8]> {
    bytes_of(bytes, PROJECT)
}

/// Layers as Photoshop keeps them in a TIFF. `kind` is the TIFF's number for
/// its kind of color.
pub fn layers(bytes: &[u8], kind: u16) -> Option<Result<Loaded, IoError>> {
    let data = bytes_of(bytes, LAYERS)?;
    let resources = bytes_of(bytes, RESOURCES).unwrap_or_default();
    let mut decoder = Decoder::new(Cursor::new(bytes)).ok()?;
    let (width, height) = decoder.dimensions().ok()?;
    let mut number = |tag| decoder.find_tag_unsigned_vec::<u16>(tag).ok().flatten();
    let sheet = Sheet {
        width,
        height,
        bits: *number(Tag::BitsPerSample)?.first()?,
        mode: match kind {
            0 | 1 => psd::raw::GRAY,
            5 => psd::raw::CMYK,
            8 | 9 => psd::raw::LAB,
            _ => psd::raw::RGB,
        },
        little: bytes.starts_with(b"II"),
    };
    let icc = bytes_of(bytes, PROFILE);
    psd::in_tiff::open(data, resources, icc, &sheet)
}

pub fn read(bytes: &[u8]) -> Found {
    let mut found = Found::default();
    let Ok(mut decoder) = Decoder::new(Cursor::new(bytes)) else {
        return found;
    };
    let unit = decoder
        .find_tag_unsigned::<u16>(Tag::ResolutionUnit)
        .ok()
        .flatten()
        .unwrap_or(2);
    let x = match decoder.find_tag(Tag::XResolution) {
        Ok(Some(Value::Rational(n, d))) if d > 0 => Some(n as f32 / d as f32),
        Ok(Some(Value::Float(f))) => Some(f),
        _ => None,
    };
    if let Some(x) = x.filter(|x| *x > 0.0) {
        found.dpi = match unit {
            2 => Some(x),
            3 => Some(super::snap_dpi(x * 2.54)),
            _ => None,
        };
    }
    if let Some(xmp) = bytes_of(bytes, XMP) {
        found.meta.xmp = xmp.to_vec();
    }
    found.records = bytes_of(bytes, RESOURCES).unwrap_or_default().to_vec();
    found.icc = bytes_of(bytes, PROFILE).map(<[u8]>::to_vec);
    // Some programs write IPTC as larger numbers.
    let iptc = bytes_of(bytes, IPTC).map(<[u8]>::to_vec);
    let iptc = iptc.or_else(|| decoder.get_tag_u8_vec(Tag::Unknown(IPTC)).ok());
    found.meta.iptc = iptc.unwrap_or_default();
    found
}
