//! The samples of a TIFF in the picture's own values: gray, inks, Lab or
//! separate channels, with transparency and further channels after them.

use super::plates::{self, Plate, Way, samples};
use crate::depth::Depth;
use crate::doc::{ChannelKind, Document};
use crate::mode::ColorMode;

/// The samples of the flat picture, as they go into the file.
pub(super) struct Samples {
    /// Gray (1), RGB (2), separated inks (5) or Lab (8).
    pub light: u16,
    pub count: u16,
    pub wide: usize,
    pub data: Vec<u8>,
    /// What the samples after the colors are.
    pub extras: Vec<u16>,
    /// The names of inks other than those of CMYK.
    pub names: Vec<String>,
}

/// Transparency that the colors do not hold.
pub const STRAIGHT: u16 = 2;
/// A channel the picture itself has no use for.
const CHANNEL: u16 = 0;

/// Whether some pixel is not whole.
fn see_through(doc: &Document) -> bool {
    doc.info.mode != ColorMode::Multichannel
        && doc.background().is_none()
        && samples(doc, &[plates::coverage()], 1, Way::Light)
            .iter()
            .any(|v| *v < 255)
}

/// Flips every sample of the channels `which`, or only their highest bits.
fn flip(data: &mut [u8], count: usize, wide: usize, which: &[usize], bits: u8) {
    for px in data.chunks_exact_mut(count * wide) {
        for k in which {
            px[k * wide] ^= bits;
            if wide == 2 && bits == 0xff {
                px[k * wide + 1] ^= bits;
            }
        }
    }
}

/// Lab's a and b count from -128 to 127 there.
fn signed(data: &mut [u8], count: usize, wide: usize) {
    if wide == 2 {
        for px in data.chunks_exact_mut(count * 2) {
            for k in [2, 4] {
                let v = u32::from(u16::from_be_bytes([px[k], px[k + 1]]));
                let v = (v * 65_280 + 32_767) / 65_535;
                px[k..k + 2].copy_from_slice(&(v as u16).to_be_bytes());
            }
        }
    }
    flip(data, count, wide, &[1, 2], 0x80);
}

pub(super) fn own(doc: &Document) -> Samples {
    let colors = plates::of_picture(doc);
    let (light, way) = match doc.info.mode {
        ColorMode::Cmyk | ColorMode::Multichannel => (5, Way::Amount),
        ColorMode::Lab => (8, Way::Light),
        ColorMode::Gray | ColorMode::Bitmap => (1, Way::Light),
        _ => (2, Way::Light),
    };
    let names = match doc.info.mode {
        ColorMode::Multichannel => colors.iter().map(|p| p.name.clone()).collect(),
        _ => Vec::new(),
    };
    let mut all: Vec<Plate> = colors;
    let mut extras = Vec::new();
    if see_through(doc) {
        all.push(plates::coverage());
        extras.push(STRAIGHT);
    }
    let first = all.len();
    all.extend(plates::of_channels(doc));
    extras.resize(extras.len() + all.len() - first, CHANNEL);
    let wide = if doc.depth == Depth::Eight { 1 } else { 2 };
    let count = all.len();
    let mut data = samples(doc, &all, wide, way);
    if light == 8 {
        signed(&mut data, count, wide);
    }
    if way == Way::Amount {
        // Spot channels are light in every kind of picture, as in a PSD.
        let spot = |c: &crate::doc::Channel| matches!(c.kind, ChannelKind::Spot { .. });
        let at = doc.channels().iter().enumerate().filter(|(_, c)| spot(c));
        let which: Vec<usize> = at.map(|(i, _)| first + i).collect();
        flip(&mut data, count, wide, &which, 0xff);
    }
    Samples {
        light,
        count: count as u16,
        wide,
        data,
        extras,
        names,
    }
}
