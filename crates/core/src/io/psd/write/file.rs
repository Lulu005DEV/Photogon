//! Puts a PSD or PSB together from a document.

use std::collections::BTreeMap;
use std::sync::Arc;

use rayon::prelude::*;

use super::super::{Warnings, raw};
use super::Block;
use super::book::Book;
use super::color::colors_of;
use super::draft;
use super::keep::Compared;
use super::layers::{Item, Source, items};
use super::out::Out;
use super::pack::Bits;
use super::record::{Made, Shape, group_end, layer};
use super::resources::{self, Listed};
use super::whole::{blocks, merged, numbers};
use crate::depth::Depth;
use crate::doc::Document;
use crate::doc::kept::{Kept, KeptFile};
use crate::mode::ColorMode;

/// The most pixels a side in each layout.
const PSD_EDGE: u32 = 30_000;

/// What a document came from, if that can still say something about it: a PSD
/// of the same mode and depth.
fn kept(doc: &Document, shape: Shape) -> Option<Arc<KeptFile>> {
    let Kept(file) = doc.extras.kept.as_ref()?;
    (file.mode == shape.mode && file.bits == shape.bits.count()).then(|| file.clone())
}

pub(super) fn notes(doc: &Document, warnings: &mut Warnings) {
    let mode = &doc.info.mode;
    if matches!(mode, ColorMode::Indexed(_)) {
        warnings.file(&format!(
            "PSD files are saved as RGB; the {} mode was not kept",
            mode.label()
        ));
    }
    if matches!(mode, ColorMode::Bitmap | ColorMode::Duotone(_)) {
        warnings.file(&format!("The {} mode is saved as Grayscale", mode.label()));
    }
    if doc.selection.is_some() {
        warnings.file("The selection is not saved in PSD files");
    }
    if !doc.extras.variables.is_empty() {
        warnings.file("Variables and data sets are not saved in PSD files");
    }
    if !doc.extras.timeline.is_empty() {
        warnings.file("The animation timeline is not saved in PSD files");
    }
}

/// The records and their channels, as one piece.
fn section(out: &mut Out, all: &[Made], clear: bool) {
    let count = all.len() as i16;
    // Below zero: the flattened picture's first extra channel is its
    // transparency.
    out.i16(if clear { -count } else { count });
    all.iter().for_each(|m| out.put(&m.record));
    all.iter().flat_map(|m| &m.data).for_each(|d| out.put(d));
    out.pad(0, 2);
}

/// The signature of a block in a PSB, and whether its length takes eight
/// bytes there.
fn wide_block(key: &[u8; 4]) -> (&'static [u8; 4], bool) {
    match key {
        b"LMsk" | b"lnk2" | b"FEid" | b"FXid" => (b"8BIM", true),
        b"FMsk" | b"cinf" | b"lnkE" | b"pths" | b"Lr16" | b"Lr32" | b"Layr" | b"Mt16" | b"Mt32"
        | b"Mtrn" | b"Alph" | b"PxSD" => (b"8B64", true),
        _ => (b"8BIM", false),
    }
}

/// Everything a file holds besides its header and the flattened picture.
pub(super) struct Parts {
    /// The records of the layers and their channels.
    pub(super) layers: Vec<u8>,
    pub(super) blocks: Vec<Block>,
    pub(super) resources: Vec<u8>,
    /// Some of the picture is see-through.
    pub(super) clear: bool,
}

/// The key under which layers deeper than 8 bits are kept.
pub(super) fn deep(shape: Shape) -> Option<&'static [u8; 4]> {
    match shape.bits {
        Bits::Eight => None,
        Bits::Sixteen => Some(b"Lr16"),
        Bits::Float => Some(b"Lr32"),
    }
}

pub(super) fn shape(doc: &Document, wide: bool) -> Shape {
    Shape {
        bits: match doc.depth {
            Depth::Eight => Bits::Eight,
            Depth::Sixteen => Bits::Sixteen,
            Depth::Float => Bits::Float,
        },
        mode: match doc.info.mode {
            ColorMode::Gray | ColorMode::Bitmap | ColorMode::Duotone(_) => raw::GRAY,
            ColorMode::Cmyk => raw::CMYK,
            ColorMode::Lab => raw::LAB,
            ColorMode::Multichannel => raw::MULTICHANNEL,
            _ => raw::RGB,
        },
        wide,
        light: doc.is_light(),
    }
}

pub(super) fn parts(doc: &Document, shape: Shape, warnings: &mut Warnings) -> Parts {
    let file = kept(doc, shape);
    let file = file.as_deref();
    let known = file.map(|f| f.patterns.clone().into_iter().collect());
    let mut book = Book::new(&doc.extras.patterns, known.unwrap_or_default());
    let compared = Compared::of(doc, file);
    let mut source = Source {
        doc,
        file,
        numbers: numbers(doc, file),
        drafts: draft::blocks(doc, shape, &compared, warnings),
        inner: BTreeMap::new(),
        filtered: Vec::new(),
        compared,
    };
    let list = if shape.mode == raw::MULTICHANNEL {
        Vec::new()
    } else {
        items(&mut source, &mut book, warnings)
    };
    let made: Vec<Made> = list.par_iter().map(|i| record(i, shape)).collect();
    // A Background covers everything, so nothing of the picture is clear.
    let clear = doc.background().is_none() && shape.mode != raw::MULTICHANNEL;
    let active = doc
        .active
        .and_then(|id| Some((id, *source.numbers.get(&id)?)));
    let at =
        |i: &Item| matches!(i, Item::Layer { layer, .. } if Some(layer.id) == active.map(|a| a.0));
    let listed = Listed {
        links: list.iter().map(|i| i.link()).collect(),
        active: active.map(|a| a.1),
        active_at: list.iter().position(at).unwrap_or(0) as u16,
    };
    let mut resources = Out::default();
    resources::write(
        &mut resources,
        &resources::all(doc, file, &listed, clear, warnings),
    );
    let mut layers = Out::default();
    section(&mut layers, &made, clear);
    Parts {
        layers: layers.bytes,
        blocks: blocks(doc, file, &book, &source, shape),
        resources: resources.bytes,
        clear,
    }
}

pub(super) fn tagged(out: &mut Out, key: &[u8; 4], data: &[u8], wide: bool) {
    let (signature, long) = if wide {
        wide_block(key)
    } else {
        (b"8BIM", false)
    };
    out.put(signature);
    out.put(key);
    out.section(long, 4, |o| o.put(data));
}

/// The whole file. `wide` is the PSB layout.
pub fn bytes(doc: &Document, wide: bool, warnings: &mut Warnings) -> Vec<u8> {
    colors_of(doc.own(), || whole(doc, wide, warnings))
}

fn whole(doc: &Document, wide: bool, warnings: &mut Warnings) -> Vec<u8> {
    let shape = shape(doc, wide);
    notes(doc, warnings);
    if !wide && doc.width.max(doc.height) > PSD_EDGE {
        warnings.file("The picture is larger than a PSD may be; save it as a PSB");
    }
    let parts = parts(doc, shape, warnings);
    let clear = parts.clear;
    let mut out = Out::default();
    out.put(b"8BPS");
    out.u16(if wide { 2 } else { 1 });
    out.zeros(6);
    let sheets = if shape.mode == raw::MULTICHANNEL {
        doc.root().len()
    } else {
        shape.colors() + usize::from(clear)
    };
    out.u16((sheets + doc.channels().len()) as u16);
    out.u32(doc.height);
    out.u32(doc.width);
    out.u16(shape.bits.count());
    out.u16(shape.mode);
    // 32-bit files carry a word about how they are shown; none is fine too.
    out.u32(0);
    out.put(&parts.resources);
    out.section(wide, 2, |out| {
        let own = &parts.layers;
        if shape.mode == raw::MULTICHANNEL {
            out.length(0, wide);
        } else if deep(shape).is_none() {
            out.section(wide, 4, |o| o.put(own));
        } else {
            out.length(0, wide);
        }
        out.u32(0); // no mask for the whole picture
        if let Some(key) = deep(shape).filter(|_| shape.mode != raw::MULTICHANNEL) {
            tagged(out, key, own, wide);
        }
        parts
            .blocks
            .iter()
            .for_each(|(key, data)| tagged(out, key, data, wide));
    });
    merged(&mut out, doc, shape, clear);
    out.bytes
}

fn record(item: &Item, shape: Shape) -> Made {
    match item {
        Item::End { blocks } => group_end(shape, blocks),
        Item::Layer {
            layer: own,
            pixels,
            mask_rect,
            blocks,
        } => {
            let from = pixels
                .as_ref()
                .map(|(p, rect)| (p.as_ref().unwrap_or(&own.pixels), *rect));
            layer(own, shape, from, *mask_rect, blocks)
        }
    }
}
