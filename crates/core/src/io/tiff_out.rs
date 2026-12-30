//! TIFF at the document's depth, with resolution, XMP, IPTC, profile, channels
//! and layers.

use super::embed::Embed;
use super::options::Options;
use super::tiff_file::{Kind, Picture, TiffFile};
use super::tiff_own::{STRAIGHT, Samples, own};
use super::{IoError, project, psd};
use crate::composite::{flatten, flatten_px};
use crate::depth::Depth;
use crate::doc::Document;
use crate::mode::ColorMode;
use crate::transfer::decode_pixel;

/// Tag numbers that Adobe's software uses in TIFF files.
pub const XMP: u16 = 700;
pub const IPTC: u16 = 33_723;
pub const RESOURCES: u16 = 34_377;
pub const PROFILE: u16 = 34_675;
/// The layers as a PSD has them.
pub const LAYERS: u16 = 37_724;
/// Where Photogon keeps the layers in its own way: a whole project file, in a
/// tag from the range free for private use.
pub const PROJECT: u16 = 65_112;

fn to_u16(v: f32) -> [u8; 2] {
    ((v.clamp(0.0, 1.0) * 65535.0 + 0.5) as u16).to_be_bytes()
}

/// Colour samples with one straight-alpha sample per pixel. 32-bit documents
/// are written as linear light, as other editors do.
fn colors(doc: &Document, gray: bool) -> Samples {
    let (wide, data) = match doc.depth {
        Depth::Eight => (1, flatten(doc).as_flattened().to_vec()),
        Depth::Sixteen => {
            let px = flatten_px(doc);
            (2, px.iter().flatten().flat_map(|v| to_u16(*v)).collect())
        }
        Depth::Float => {
            let px = flatten_px(doc).into_iter().flat_map(decode_pixel);
            (4, px.flat_map(f32::to_be_bytes).collect())
        }
    };
    if gray {
        // The first colour stands for all three.
        let one = |p: &[u8]| [&p[..wide], &p[3 * wide..]].concat();
        let data = data.chunks_exact(4 * wide).flat_map(one).collect();
        return Samples {
            light: 1,
            count: 2,
            wide,
            data,
            extras: vec![STRAIGHT],
            names: Vec::new(),
        };
    }
    Samples {
        light: 2,
        count: 4,
        wide,
        data,
        extras: vec![STRAIGHT],
        names: Vec::new(),
    }
}

/// The inks of a picture that are not simply those of CMYK.
fn inks(file: &mut TiffFile, names: &[String]) {
    const MANY: u16 = 2;
    file.shorts(332, &[MANY]);
    file.shorts(334, &[names.len() as u16]);
    let plain = |n: &String| n.replace('\0', " ") + "\0";
    let all: String = names.iter().map(plain).collect();
    file.tag(333, Kind::Ascii, all.into_bytes());
}

/// `whole` is the document with its layers, kept beside the flat picture when
/// the options ask for it. Gives the file and what could not be written.
pub fn tiff(
    whole: &Document,
    doc: &Document,
    embed: &Embed,
    o: &Options,
) -> Result<(Vec<u8>, Vec<String>), IoError> {
    // Few programs open gray with transparency at 32 bits.
    let gray = doc.info.mode == ColorMode::Gray && (doc.depth != Depth::Float || o.tiff_layers);
    let plain = !matches!(
        doc.info.mode,
        ColorMode::Cmyk | ColorMode::Lab | ColorMode::Multichannel
    );
    let samples = if doc.depth == Depth::Float || (plain && doc.channels().is_empty()) {
        colors(doc, gray)
    } else {
        own(doc)
    };
    let mut file = TiffFile::new();
    let picture = Picture {
        width: doc.width,
        height: doc.height,
        samples: samples.count,
        wide: samples.wide,
        data: &samples.data,
    };
    file.picture(&picture, o.tiff)?;
    file.shorts(262, &[samples.light]);
    if !samples.extras.is_empty() {
        file.shorts(338, &samples.extras);
    }
    if !samples.names.is_empty() {
        inks(&mut file, &samples.names);
    }
    let dpi = (f64::from(embed.dpi) * 10_000.0).round() as u32;
    for side in [282, 283] {
        let parts = [dpi, 10_000u32].map(u32::to_be_bytes);
        file.tag(side, Kind::Rational, parts.concat());
    }
    file.shorts(296, &[2]);
    if let Some(icc) = embed.icc {
        file.tag(PROFILE, Kind::Undefined, icc.to_vec());
    }
    if !embed.xmp.is_empty() {
        file.tag(XMP, Kind::Byte, embed.xmp.to_vec());
    }
    if !embed.iptc.is_empty() {
        file.tag(IPTC, Kind::Undefined, embed.iptc.to_vec());
    }
    let mut notes = Vec::new();
    if o.tiff_layers {
        let ((layers, resources), lost) = psd::for_tiff(whole)?;
        file.tag(LAYERS, Kind::Undefined, layers);
        file.tag(RESOURCES, Kind::Byte, resources);
        file.tag(PROJECT, Kind::Undefined, project::to_bytes(whole)?);
        notes = lost;
    } else {
        let mut records = Vec::new();
        if samples.extras.contains(&0) || !samples.names.is_empty() {
            // Their names and colors stand where Photoshop keeps them.
            let clear = samples.extras.contains(&STRAIGHT);
            records = psd::channel_names(doc, clear);
        }
        records.extend_from_slice(embed.paths);
        if !records.is_empty() {
            file.tag(RESOURCES, Kind::Byte, records);
        }
    }
    if doc.depth == Depth::Float && !whole.channels().is_empty() && !o.tiff_layers {
        notes.push("A 32-bit TIFF does not hold alpha channels here".into());
    }
    Ok((file.finish()?, notes))
}
