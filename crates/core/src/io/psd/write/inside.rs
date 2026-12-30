//! The files inside smart objects, and what their filters work on.

use super::Block;
use super::book::unique;
use super::out::Out;
use super::pack::{Bits, packed_rows};
use super::record::Shape;
use crate::doc::{Document, Source};
use crate::geom::IRect;
use crate::tile::{InkPx, Pixels, Plane};

/// A file inside the PSD: its name there, and all that is kept with it.
pub struct Inner {
    pub id: String,
    pub record: Vec<u8>,
}

/// The original of a smart object as a file of its own: its layers if it has
/// some, otherwise its picture.
fn file(source: &Source, dpi: f32) -> Option<Vec<u8>> {
    let mut doc = match &source.contents {
        Some(own) => own.as_ref().clone(),
        None => {
            let mut doc = Document::empty(source.w, source.h);
            doc.depth = source.pixels.depth();
            let mut layer = crate::doc::Layer::raster(doc.allocate_id(), "Layer 1");
            layer.pixels = source.pixels.clone();
            doc.insert_top(layer);
            doc.info.dpi = dpi;
            doc
        }
    };
    doc.selection = None;
    super::super::to_bytes_as(&doc, true).ok().map(|f| f.0)
}

/// `None` if the file cannot be made.
pub fn inner(source: &Source, dpi: f32) -> Option<Inner> {
    let data = file(source, dpi)?;
    let id = unique((source.id, &source.name, data.len()));
    let stem = source
        .name
        .rsplit_once('.')
        .map_or(source.name.as_str(), |s| s.0);
    let name = if stem.is_empty() {
        "Smart Object"
    } else {
        stem
    };
    let mut out = Out::default();
    out.put(b"liFD");
    out.u32(2);
    out.pascal(&id, 1);
    out.unicode(&format!("{name}.psb"));
    out.put(b"8BPB8BIM");
    out.length(data.len(), true);
    out.u8(0);
    out.put(&data);
    Some(Inner {
        id,
        record: out.bytes,
    })
}

/// The block with all the files.
pub fn block<'a>(records: impl Iterator<Item = &'a [u8]>) -> Option<Block> {
    let mut out = Out::default();
    for record in records {
        out.length(record.len(), true);
        out.put(record);
        out.pad(0, 4);
    }
    (!out.bytes.is_empty()).then_some((*b"lnk2", out.bytes))
}

/// What the smart filters of one layer work on, and their mask.
pub struct Filtered<'a> {
    /// The layer's own name in the file, not that of the file inside.
    pub place: String,
    /// The layer before its filters, in canvas coordinates.
    pub before: Pixels,
    pub mask: Option<&'a Plane<u8>>,
    pub offset: (i32, i32),
}

fn sheet(out: &mut Out, rect: IRect, bits: Bits, values: &[f32]) {
    let mut bytes = Vec::new();
    bits.row(values, &mut bytes);
    out.section(true, 1, |o| {
        if bits == Bits::Eight {
            o.u16(1);
            let (sizes, data) = packed_rows(&bytes, rect.w as usize);
            // Four bytes each here, even in a PSD.
            sizes.iter().for_each(|s| o.u32(*s as u32));
            o.put(&data);
        } else {
            o.u16(0);
            o.put(&bytes);
        }
    });
}

fn corners(out: &mut Out, r: IRect) {
    [r.y, r.x, r.bottom(), r.right()]
        .into_iter()
        .for_each(|v| out.i32(v));
}

/// The block with what filters work on.
pub fn effects(all: &[Filtered], canvas: IRect, shape: Shape) -> Option<Block> {
    let bits = shape.bits;
    /// Room for this many colors, then a mask's place and one for clearness.
    const ROOM: usize = 24;
    if all.is_empty() {
        return None;
    }
    let mut out = Out::default();
    out.u32(3);
    out.section(true, 1, |out| {
        for one in all {
            out.pascal(&one.place, 1);
            out.u32(1);
            out.section(true, 1, |o| {
                corners(o, canvas);
                o.u32(u32::from(bits.count()));
                o.u32(ROOM as u32);
                let px = one.before.read_inks(canvas);
                for i in 0..ROOM + 2 {
                    let k = match i {
                        25 => None,
                        i if i < shape.colors() => Some(i),
                        _ => {
                            o.u32(0);
                            continue;
                        }
                    };
                    let value = |p: &InkPx| k.map_or(p[3], |k| shape.number(p, k));
                    let values: Vec<f32> = px.iter().map(value).collect();
                    o.u32(1);
                    sheet(o, canvas, bits, &values);
                }
            });
            out.u8(u8::from(one.mask.is_some()));
            if let Some(mask) = one.mask {
                corners(out, canvas);
                let own = canvas.translate(-one.offset.0, -one.offset.1);
                let values = mask.read_rect(own);
                let values: Vec<f32> = values.iter().map(|v| f32::from(*v) / 255.0).collect();
                sheet(out, canvas, bits, &values);
            }
        }
    });
    out.pad(0, 4);
    Some((*b"FEid", out.bytes))
}

/// The file's old entries with the new ones after them.
pub fn joined(old: &[u8], new: Option<Block>) -> Option<Vec<u8>> {
    /// A version and the length of what follows.
    const HEAD: usize = 12;
    let own = |b: &[u8]| -> Vec<u8> {
        let long = b
            .get(4..HEAD)
            .and_then(|l| l.try_into().ok())
            .map_or(0, u64::from_be_bytes);
        let end = (HEAD as u64 + long).min(b.len() as u64) as usize;
        b.get(HEAD..end).unwrap_or_default().to_vec()
    };
    let mut all = own(old);
    all.extend(new.map(|b| own(&b.1)).unwrap_or_default());
    if all.is_empty() {
        return None;
    }
    let mut out = Out::default();
    out.u32(3);
    out.length(all.len(), true);
    out.put(&all);
    out.pad(0, 4);
    Some(out.bytes)
}
