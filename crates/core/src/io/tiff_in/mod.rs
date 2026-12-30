//! TIFF files that are not plain RGB or gray: inks, Lab, separate channels,
//! and pictures with channels next to them. They are put together as a
//! flattened PSD, which is then read like any other.

mod facts;
mod samples;

use std::io::Cursor;

use tiff::decoder::{Decoder, Limits};

use facts::{ASSOCIATED, Facts, kind_at};
use samples::{planes, turn};

use super::Loaded;
use super::psd::{self, raw};
use super::tiff_out::{PROFILE, RESOURCES};
use super::tiff_tags;
use crate::doc::{ChannelKind, Document, SheetInk};
use crate::geom::IRect;
use crate::tile::Plane;

type Reader<'a> = Decoder<Cursor<&'a [u8]>>;

/// Gives the picture's only layer its transparency. `over` is for colors that
/// were already laid on nothing by it.
fn set_clear(doc: &mut Document, alpha: &[u8], wide: usize, over: Option<bool>) {
    let canvas = doc.canvas();
    let Some(layer) = doc.active_layer_mut() else {
        return;
    };
    let row = canvas.w as usize;
    for top in (0..canvas.h).step_by(256) {
        let rect = IRect::new(0, top, canvas.w, 256.min(canvas.h - top));
        let mut px = layer.read_whole(rect);
        for (i, p) in px.iter_mut().enumerate() {
            let at = (top as usize * row + i) * wide;
            let low = if wide == 2 { alpha[at + 1] } else { alpha[at] };
            let a = f32::from(u16::from_be_bytes([alpha[at], low])) / 65_535.0;
            if let Some(inks) = over.filter(|_| a > 0.0 && a < 1.0) {
                for k in [0, 1, 2, 4] {
                    p[k] = if inks {
                        1.0 - ((1.0 - p[k]) / a).min(1.0)
                    } else {
                        (p[k] / a).min(1.0)
                    };
                }
            }
            p[3] = a;
        }
        layer.write_whole(rect, &px);
    }
}

/// The ink a name stands for.
fn ink_of(name: &str) -> SheetInk {
    let color = match name.to_ascii_lowercase().as_str() {
        "cyan" => [0, 158, 224, 255],
        "magenta" => [230, 0, 126, 255],
        "yellow" => [255, 237, 0, 255],
        _ => [0, 0, 0, 255],
    };
    SheetInk { color, solidity: 0 }
}

fn named(doc: &mut Document, names: &[String]) {
    for (id, name) in doc.root().to_vec().into_iter().zip(names) {
        if let Some(layer) = doc.layer_mut(id) {
            layer.props.ink = Some(ink_of(name));
            layer.props.name.clone_from(name);
        }
    }
}

/// Opens the flat picture of a file that the other readers know too little
/// about. `bytes` are readable for the library.
fn flat(bytes: &[u8], kind: u16) -> Option<Loaded> {
    let mut d = Decoder::new(Cursor::new(bytes))
        .ok()?
        .with_limits(Limits::unlimited());
    let facts = Facts::read(&mut d, kind).filter(Facts::wanted)?;
    let resources = tiff_tags::bytes_of(bytes, RESOURCES).unwrap_or_default();
    let icc = tiff_tags::bytes_of(bytes, PROFILE);
    let mut data = planes(&mut d, &facts, bytes.len())?;
    turn(&facts, &mut data);
    let plane = data.len() / facts.samples;
    let alpha: Option<Vec<u8>> = facts
        .clear()
        .map(|k| data.drain(k * plane..(k + 1) * plane).collect());
    let head = psd::in_tiff::Sheet {
        width: facts.width,
        height: facts.height,
        bits: facts.wide as u16 * 8,
        mode: facts.mode(),
        little: false,
    };
    let file = psd::in_tiff::flat(&head, resources, icc, &data);
    drop(data);
    let mut loaded = psd::from_bytes(&file).ok()?;
    if facts.separate && resources.is_empty() {
        named(&mut loaded.doc, &facts.names);
    }
    if let Some(alpha) = alpha.filter(|_| !facts.separate) {
        let over = facts.extras.contains(&ASSOCIATED) && facts.mode() != raw::LAB;
        let over = over.then_some(facts.kind == 5);
        set_clear(&mut loaded.doc, &alpha, facts.wide, over);
        loaded.doc.name_opened();
    }
    Some(loaded)
}

/// The channels next to the colors of a layered file, which the block with
/// the layers does not hold.
fn add_channels(doc: &mut Document, bytes: &[u8], kind: u16) {
    let whole = || {
        let d = Decoder::new(Cursor::new(bytes)).ok()?;
        let facts = Facts::read(&mut d.with_limits(Limits::unlimited()), kind)?;
        facts.extras.contains(&0).then_some(())?;
        flat(bytes, kind)
    };
    let Some(other) = whole().filter(|o| o.doc.canvas() == doc.canvas()) else {
        return;
    };
    for c in other.doc.channels() {
        let spot = matches!(c.kind, ChannelKind::Spot { .. });
        let plane: Plane<u8> = c.plane.clone();
        if spot || !doc.channels().iter().any(|own| own.name == c.name) {
            doc.add_channel(Some(c.name.clone()), c.kind, plane);
        }
    }
}

/// Opens a TIFF with layers, or one whose numbers need care. `None` leaves it
/// to the plain readers. The bytes are the same afterwards.
pub fn open(bytes: &mut [u8]) -> Option<Loaded> {
    // The plain readers hold to limits of their own.
    if !tiff_tags::is_sound(bytes) {
        return None;
    }
    let Some((at, kind)) = kind_at(bytes) else {
        return super::import::with_layers(bytes, 2);
    };
    let old = [bytes[at.start], bytes[at.start + 1]];
    if matches!(kind, 0..=2 | 5 | 8 | 9) {
        // The library stops at kinds of color it does not know. As gray with
        // many samples it hands them out as they are.
        let gray = if bytes.starts_with(b"II") {
            [1, 0]
        } else {
            [0, 1]
        };
        bytes[at.clone()].copy_from_slice(&gray);
    }
    let layered = super::import::with_layers(bytes, kind).map(|mut loaded| {
        if loaded.doc.channels().is_empty() {
            add_channels(&mut loaded.doc, bytes, kind);
        }
        loaded
    });
    let opened = layered.or_else(|| {
        let mut loaded = flat(bytes, kind)?;
        super::import::about(&mut loaded, bytes);
        Some(loaded)
    });
    bytes[at].copy_from_slice(&old);
    opened
}
