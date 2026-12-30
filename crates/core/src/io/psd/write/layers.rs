//! The document's layers in the order a PSD lists them, each with its
//! blocks.

use std::collections::{BTreeMap, HashMap};

use super::super::{Warnings, anchor, mask};
use super::Block;
use super::book::Book;
use super::inside::{Filtered, Inner};
use super::keep::{Compared, merge, metadata};
use super::moments::moments;
use super::smart_layer::smart_blocks;
use super::{Notes, common, effects, fills, paths, shape};
use crate::doc::kept::KeptFile;
use crate::doc::{Document, Layer, LayerId, LayerKind};
use crate::geom::IRect;
use crate::tile::Pixels;

/// What the layers are made from, and what they need besides.
pub struct Source<'a> {
    pub doc: &'a Document,
    pub file: Option<&'a KeptFile>,
    /// The file's number for each layer.
    pub numbers: HashMap<LayerId, u32>,
    /// Text and adjustment settings.
    pub drafts: HashMap<LayerId, Vec<Block>>,
    /// Files inside smart objects, by the number of the original. `None` for
    /// one that could not be made.
    pub inner: BTreeMap<u32, Option<Inner>>,
    pub filtered: Vec<Filtered<'a>>,
    pub compared: Compared,
}

pub enum Item<'a> {
    /// The end of a group, which comes before the layers in it.
    End { blocks: Vec<Block> },
    Layer {
        layer: &'a Layer,
        /// Pixels other than the layer's own, and where they lie. None at all
        /// for groups and adjustments.
        pixels: Option<(Option<Pixels>, IRect)>,
        mask_rect: IRect,
        blocks: Vec<Block>,
    },
}

impl Item<'_> {
    pub fn link(&self) -> u16 {
        match self {
            Self::End { .. } => 0,
            Self::Layer { layer, .. } => layer.props.link as u16,
        }
    }
}

pub fn items<'a>(
    source: &mut Source<'a>,
    book: &mut Book,
    warnings: &mut Warnings,
) -> Vec<Item<'a>> {
    let mut out = Vec::new();
    let doc = source.doc;
    add(source, book, warnings, doc.root(), &mut out);
    out
}

fn add<'a>(
    source: &mut Source<'a>,
    book: &mut Book,
    warnings: &mut Warnings,
    ids: &[LayerId],
    out: &mut Vec<Item<'a>>,
) {
    let doc = source.doc;
    for layer in ids.iter().filter_map(|&id| doc.layer(id)) {
        if let LayerKind::Group { children, .. } = &layer.props.kind {
            out.push(Item::End {
                blocks: vec![common::divider(3, None)],
            });
            add(source, book, warnings, children, out);
        }
        let old = source.file.and_then(|f| f.layers.get(&layer.id));
        let point = old.and_then(|was| was.blocks.iter().find(|b| b.0 == *b"fxrp"));
        let from = point
            .and_then(|b| anchor::reference(&b.1))
            .unwrap_or_default();
        let mut unsaid = Warnings::default();
        let said = if source.compared.quiet(layer.id) {
            &mut unsaid
        } else {
            &mut *warnings
        };
        let new = blocks(source, book, said, layer, from);
        let mut own = match (old, source.compared.get(layer.id)) {
            (Some(was), Some(same)) => merge(was, same, new, &layer.props.name, warnings),
            _ => new,
        };
        own.push(common::point(from));
        own.push(common::number(
            source.numbers.get(&layer.id).copied().unwrap_or(0),
        ));
        let kept = old.map_or_else(Vec::new, |was| metadata(&was.blocks));
        own.extend(moments(source, layer, kept));
        if layer.props.mask_unlinked && layer.mask.is_some() {
            let note = "A mask unlinked from its layer is saved as linked";
            warnings.layer(note, &layer.props.name);
        }
        let smart = own.iter().any(|b| b.0 == *b"SoLd");
        out.push(Item::Layer {
            layer,
            pixels: pixels(doc, layer, smart),
            mask_rect: layer
                .mask
                .as_ref()
                .map_or(IRect::EMPTY, |m| mask::extent(layer, m)),
            blocks: own,
        });
    }
}

/// `smart` says that the layer is written as a smart object. Its pixels are
/// then those without the mask of its filters, which is written beside them.
fn pixels(doc: &Document, layer: &Layer, smart: bool) -> Option<(Option<Pixels>, IRect)> {
    match &layer.props.kind {
        LayerKind::Group { .. } | LayerKind::Adjustment(_) => None,
        LayerKind::Fill(fill) => {
            let flat = doc.drawn_fill(fill, layer.props.offset);
            Some((Some(flat), doc.canvas()))
        }
        _ if layer.is_background() => Some((None, doc.canvas())),
        _ => {
            let whole = smart.then(|| doc.filtered_everywhere(layer.id)).flatten();
            let (dx, dy) = layer.props.offset;
            let bounds = whole.as_ref().map(Pixels::alpha_bounds);
            let rect = bounds.map_or_else(|| layer.pixel_bounds(), |b| b.translate(dx, dy));
            Some((whole, rect))
        }
    }
}

/// Everything about the layer in Photogon's own words.
fn blocks<'a>(
    source: &mut Source<'a>,
    book: &mut Book,
    warnings: &mut Warnings,
    layer: &'a Layer,
    from: anchor::Point,
) -> Vec<Block> {
    let doc = source.doc;
    let p = &layer.props;
    let mut out = vec![common::name(layer)];
    if let LayerKind::Group { expanded, .. } = &p.kind {
        out.push(common::divider(if *expanded { 1 } else { 2 }, Some(layer)));
    }
    out.extend(common::blending(layer));
    out.extend(common::marks(layer));
    out.extend(p.artboard.as_ref().map(common::artboard));
    let turned = anchor::outward(doc, layer, from);
    let (light, style) = (doc.extras.light, &turned.props.effects);
    out.extend(effects::block(style, light, book));
    out.extend(source.drafts.remove(&layer.id).into_iter().flatten());
    let mut notes = Notes {
        layer: &p.name,
        warnings,
    };
    // A smart object stays itself; the others may be filled with patterns.
    if let LayerKind::Smart(spec) = &p.kind {
        out.extend(smart_blocks(source, layer, spec, &mut notes));
    }
    match &turned.props.kind {
        LayerKind::Shape(spec) => {
            out.extend(shape::blocks(
                spec,
                p.offset,
                doc.canvas(),
                book,
                &mut notes,
            ));
        }
        LayerKind::Fill(fill) => {
            let (key, d) = fills::content(fill, book);
            out.push((*key, d.block()));
        }
        _ => {}
    }
    let shape = matches!(p.kind, LayerKind::Shape(_));
    if let (Some(v), Some(path)) = (&p.vector_mask, layer.vector_mask_path()) {
        if shape {
            notes.add("The vector mask of a shape is not saved; a PSD has room for one outline");
        } else {
            let whole = !v.hide;
            let inside = paths::Inside::EvenOdd;
            out.push((
                *b"vmsk",
                paths::mask(&path, doc.canvas(), inside, whole, v.disabled),
            ));
        }
    }
    out
}
