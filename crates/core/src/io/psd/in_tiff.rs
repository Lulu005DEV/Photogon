//! The layers inside a TIFF: the same blocks as in a PSD, in a tag of their
//! own, in the byte order of the TIFF.
//!
//! Written from Adobe's published "Photoshop TIFF Technical Notes".

use super::raw;
use super::swap;
use super::write::Out;
use crate::io::{IoError, Loaded};

/// What the tag starts with.
pub const TITLE: &[u8] = b"Adobe Photoshop Document Data Block\0";

/// What the TIFF says about its picture.
pub struct Sheet {
    pub width: u32,
    pub height: u32,
    pub bits: u16,
    /// A PSD's number for its kind of color.
    pub mode: u16,
    /// The bytes of a number run from the smallest to the largest.
    pub little: bool,
}

/// Puts a PSD without its flattened picture together, for the PSD reader.
fn as_psd(data: &[u8], resources: &[u8], icc: Option<&[u8]>, sheet: &Sheet) -> Option<Vec<u8>> {
    let turned;
    let mut blocks = data.strip_prefix(TITLE)?;
    if sheet.little {
        turned = swap::blocks(blocks, 4);
        blocks = &turned;
    }
    let mut out = Out::default();
    let channels = match sheet.mode {
        raw::GRAY => 1,
        raw::CMYK => 4,
        _ => 3,
    };
    head(&mut out, sheet, channels, resources, icc);
    // An 8-bit PSD keeps its layers before the blocks, not in one of them.
    let start = blocks.get(..12)?;
    let long = u32::from_be_bytes([start[8], start[9], start[10], start[11]]) as usize;
    let first = blocks
        .get(12..12 + long)
        .filter(|_| &start[4..8] == b"Layr");
    out.section(false, 2, |o| {
        o.section(false, 4, |o| o.put(first.unwrap_or_default()));
        o.u32(0);
        let rest = if first.is_some() {
            12 + long.next_multiple_of(4)
        } else {
            0
        };
        o.put(blocks.get(rest..).unwrap_or_default());
    });
    Some(out.bytes)
}

/// The parts of a PSD before its layers.
fn head(out: &mut Out, sheet: &Sheet, channels: u16, resources: &[u8], icc: Option<&[u8]>) {
    const ICC: [u8; 6] = *b"8BIM\x04\x0f";
    out.put(b"8BPS");
    out.u16(1);
    out.zeros(6);
    out.u16(channels);
    out.u32(sheet.height);
    out.u32(sheet.width);
    out.u16(sheet.bits);
    out.u16(sheet.mode);
    out.u32(0);
    // Resources are always the big way round.
    out.section(false, 1, |o| {
        o.put(resources);
        let missing = !resources.windows(6).any(|w| w == ICC);
        if let Some(icc) = icc.filter(|_| missing) {
            o.put(&ICC);
            o.u16(0);
            o.section(false, 2, |o| o.put(icc));
        }
    });
}

/// A PSD without layers, from its samples, channel after channel.
pub fn flat(sheet: &Sheet, resources: &[u8], icc: Option<&[u8]>, data: &[u8]) -> Vec<u8> {
    let one = sheet.width as usize * sheet.height as usize * usize::from(sheet.bits / 8);
    let mut out = Out::default();
    head(
        &mut out,
        sheet,
        (data.len() / one.max(1)) as u16,
        resources,
        icc,
    );
    out.u32(0);
    out.u16(0);
    out.put(data);
    out.bytes
}

/// Opens the layers; `None` when there are none to open.
pub fn open(
    data: &[u8],
    resources: &[u8],
    icc: Option<&[u8]>,
    sheet: &Sheet,
) -> Option<Result<Loaded, IoError>> {
    let psd = as_psd(data, resources, icc, sheet)?;
    raw::parse(&psd).filter(|r| !r.layers.is_empty())?;
    let mut opened = super::from_bytes(&psd);
    // Gradient maps and filter masks are the ones not turned round.
    let has = |key: &[u8]| data.windows(8).any(|w| w == key);
    if sheet.little
        && has(b"MIB8mdrg")
        && let Ok(loaded) = &mut opened
    {
        let note = "A Gradient Map in this TIFF could not be read, so its layer is empty. A PSD of the same picture keeps it.";
        loaded.warnings.push(note.into());
    }
    Some(opened)
}
