//! What a file holds for the picture as a whole: shared blocks, the numbers
//! of its layers and the flattened picture.

use std::collections::HashMap;

use rayon::prelude::*;

use super::super::{anno, raw};
use super::book::Book;
use super::common::artboards;
use super::layers::Source;
use super::out::Out;
use super::pack::{Bits, packed_rows};
use super::record::Shape;
use super::{Block, inside};
use crate::depth::Px;
use crate::doc::kept::KeptFile;
use crate::doc::{ChannelKind, Document, LayerId};
use crate::io::plates;
use crate::space::lab::NEUTRAL;
use crate::transfer::decode_pixel;

/// The file's blocks for the whole picture.
pub fn blocks(
    doc: &Document,
    file: Option<&KeptFile>,
    book: &Book,
    source: &Source,
    shape: Shape,
) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    // Old and new records of a list, one after the other.
    let old = |key: &[u8; 4]| file.and_then(|f| f.block(key)).unwrap_or_default();
    let mut tiles = old(b"Patt").to_vec();
    let known = |id: &str| file.is_some_and(|f| f.patterns.values().any(|p| p == id));
    tiles.extend(book.block(known));
    if !tiles.is_empty() {
        out.push((*b"Patt", tiles));
    }
    let new: Vec<&[u8]> = source
        .inner
        .values()
        .flatten()
        .map(|i| i.record.as_slice())
        .collect();
    let mut files = old(b"lnk2").to_vec();
    files.extend(
        inside::block(new.into_iter())
            .map(|b| b.1)
            .unwrap_or_default(),
    );
    if !files.is_empty() {
        out.push((*b"lnk2", files));
    }
    let fresh = inside::effects(&source.filtered, doc.canvas(), shape);
    if let Some(own) = inside::joined(old(b"FEid"), fresh) {
        out.push((*b"FEid", own));
    }
    let boards = doc.artboards().len();
    if boards > 0 {
        out.push(artboards(boards));
    }
    let notes = &doc.extras.marks.notes;
    if !notes.is_empty() {
        let was = file.and_then(|f| f.block(&anno::KEY));
        out.push((anno::KEY, anno::write(notes, was)));
    }
    let plain = |name: &str| name.is_ascii();
    if doc.paths.iter().any(|p| !p.work && !plain(&p.name)) {
        out.push(super::resources::path_names(doc));
    }
    let written = |key: &[u8; 4]| {
        const WRITTEN: [&[u8; 4]; 12] = [
            b"Anno", b"pths", b"Patt", b"lnk2", b"FEid", b"artd", b"Lr16", b"Lr32", b"Layr",
            b"Mt16", b"Mt32", b"Mtrn",
        ];
        // The text engine's own data speaks of every text layer at once.
        WRITTEN.contains(&key) || key == b"Txt2" && !source.compared.texts
    };
    let rest = file.into_iter().flat_map(|f| &f.blocks);
    out.extend(rest.filter(|b| !written(&b.0)).cloned());
    out
}

/// The channels of a flattened RGB or gray picture, and its coverage.
fn plain(doc: &Document, shape: Shape, clear: bool) -> Vec<Vec<u8>> {
    let mut px: Vec<Px> = crate::composite::flatten_px(doc);
    let float = shape.bits == Bits::Float;
    px.par_iter_mut().for_each(|p| {
        if float {
            *p = decode_pixel(*p);
        }
        // Clear parts are mixed with white, as Photoshop has them.
        let a = p[3].clamp(0.0, 1.0);
        (0..3).for_each(|k| p[k] = p[k] * a + 1.0 - a);
    });
    let color = |k: usize| {
        let values: Vec<f32> = px.iter().map(|p| p[k]).collect();
        let mut bytes = Vec::with_capacity(values.len());
        shape.bits.row(&values, &mut bytes);
        bytes
    };
    let ids = (0..shape.colors()).chain(clear.then_some(3));
    ids.collect::<Vec<_>>().into_par_iter().map(color).collect()
}

/// The same for CMYK, Lab and Multichannel, whose numbers are written as they
/// are.
fn own(doc: &Document, shape: Shape, clear: bool) -> Vec<Vec<u8>> {
    let mut plates = plates::of_picture(doc);
    let colors = plates.len();
    plates.push(plates::coverage());
    let count = plates.len();
    let all = plates::samples(doc, &plates, 2, plates::Way::Light);
    let value =
        |p: &[u8], k: usize| f32::from(u16::from_be_bytes([p[2 * k], p[2 * k + 1]])) / 65535.0;
    let plane = |k: usize| {
        let lab = shape.mode == raw::LAB;
        let white = if lab && (1..3).contains(&k) {
            NEUTRAL
        } else {
            1.0
        };
        let values: Vec<f32> = all
            .chunks_exact(2 * count)
            .map(|p| {
                if k == colors {
                    return value(p, k);
                }
                let a = value(p, colors);
                let laid = value(p, k) * a + white * (1.0 - a);
                let one = std::array::from_fn(|i| if i == k { laid } else { 0.0 });
                if lab { shape.number(&one, k) } else { laid }
            })
            .collect();
        let mut bytes = Vec::with_capacity(values.len());
        shape.bits.row(&values, &mut bytes);
        bytes
    };
    let ids: Vec<usize> = (0..colors).chain(clear.then_some(colors)).collect();
    ids.into_par_iter().map(plane).collect()
}

/// The flattened picture and the extra channels.
pub fn merged(out: &mut Out, doc: &Document, shape: Shape, clear: bool) {
    let mut planes = match shape.mode {
        raw::CMYK | raw::LAB | raw::MULTICHANNEL => own(doc, shape, clear),
        _ => plain(doc, shape, clear),
    };
    let (w, h) = (doc.width as usize, doc.height as usize);
    planes.extend(doc.channels().iter().map(|c| {
        // Inks are stored as light: white is none.
        let spot = matches!(c.kind, ChannelKind::Spot { .. });
        let part = |v: &u8| f32::from(if spot { 255 - *v } else { *v }) / 255.0;
        let values: Vec<f32> = c.plane.read_rect(doc.canvas()).iter().map(part).collect();
        let mut bytes = Vec::with_capacity(values.len());
        shape.bits.row(&values, &mut bytes);
        bytes
    }));
    if shape.bits != Bits::Eight {
        out.u16(0);
        planes.iter().for_each(|p| out.put(p));
        return;
    }
    out.u16(1);
    let packed: Vec<_> = planes.par_iter().map(|p| packed_rows(p, w)).collect();
    debug_assert!(packed.iter().all(|p| p.0.len() == h));
    for (sizes, _) in &packed {
        sizes
            .iter()
            .for_each(|s| super::pack::entry(out, *s, shape.wide));
    }
    packed.iter().for_each(|(_, data)| out.put(data));
}

/// The numbers the file gives its layers: old ones stay as they were.
pub fn numbers(doc: &Document, file: Option<&KeptFile>) -> HashMap<LayerId, u32> {
    let old = |id: LayerId| {
        let blocks = &file?.layers.get(&id)?.blocks;
        let (_, data) = blocks.iter().find(|b| b.0 == *b"lyid")?;
        Some(u32::from_be_bytes(data.get(..4)?.try_into().ok()?))
    };
    let mut out: HashMap<LayerId, u32> = HashMap::new();
    let ids: Vec<LayerId> = doc.layers().map(|l| l.id).collect();
    out.extend(ids.iter().filter_map(|&id| Some((id, old(id)?))));
    let mut next = out.values().max().map_or(2, |m| m + 1);
    for id in ids {
        out.entry(id).or_insert_with(|| {
            next += 1;
            next - 1
        });
    }
    out
}
