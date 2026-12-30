//! A PSD as a document, noting everything that is not supported. `ag-psd`
//! gives the layers and their settings, `raw` the pixels and what the library
//! leaves out.

use ag_psd::psd::{Layer as PsdLayer, Psd};

use super::import_layer::{self, Context};
use super::import_tree::{differ, one_channel, order, same_place, within};
use super::raw::color::Reading;
use super::raw::{self, Raw, picture};
use super::{Warnings, anno, comps_in, extras_in, patterns_in, smart_in};
use crate::doc::{Document, Layer, LayerId, LayerKind, Light, MAX_EDGE, SheetInk};
use crate::io::{IoError, Loaded};
use crate::mode::ColorMode;

/// What the file's colour mode becomes here, with a word about it where the
/// colours are not the file's own any more.
fn mode(raw: &Raw, warnings: &mut Warnings) -> ColorMode {
    let kind = match raw.mode {
        raw::RGB => return ColorMode::Rgb,
        raw::GRAY => return ColorMode::Gray,
        raw::BITMAP => return ColorMode::Bitmap,
        raw::CMYK => return ColorMode::Cmyk,
        raw::LAB => return ColorMode::Lab,
        raw::MULTICHANNEL => return ColorMode::Multichannel,
        raw::DUOTONE => {
            warnings.file("The duotone's inks were not read, so it opened in grayscale.");
            return ColorMode::Gray;
        }
        raw::INDEXED => "indexed",
        _ => "another",
    };
    warnings.file(&format!(
        "The file is in {kind} color. It was converted to RGB, and saving it as a PSD gives an RGB file."
    ));
    ColorMode::Rgb
}

/// The channels of a Multichannel file, each with its ink.
fn channels(raw: &Raw, doc: &mut Document) {
    let about = extras_in::about(raw);
    for (i, pixels) in picture::sheets(raw).into_iter().enumerate() {
        let (name, ink) = about.get(i).cloned().unwrap_or_default();
        let name = name.unwrap_or_else(|| format!("Channel {}", i + 1));
        let (color, solidity) = ink.unwrap_or(([0, 0, 0, 255], 0));
        doc.add_sheet(&name, SheetInk { color, solidity }, pixels);
    }
}

pub fn document(psd: &Psd, raw: &Raw, bytes: &[u8]) -> Result<Loaded, IoError> {
    // What the numbers mean decides what the colors in settings are.
    let own = {
        let mut empty = Document::empty(1, 1);
        empty.info = super::info::read(psd, bytes);
        empty.info.mode = mode(raw, &mut Warnings::default());
        profile(raw, &mut empty, &mut Warnings::default());
        empty.own()
    };
    raw::setting::noting(own, || read(psd, raw, bytes))
}

fn read(psd: &Psd, raw: &Raw, bytes: &[u8]) -> Result<Loaded, IoError> {
    let (width, height) = (raw.width, raw.height);
    if width == 0 || height == 0 || width > MAX_EDGE || height > MAX_EDGE {
        return Err(IoError::Psd(format!("unsupported size {width}×{height}")));
    }
    let mut warnings = Warnings::default();
    let mut doc = Document::empty(width, height);
    doc.depth = picture::depth(raw);
    let reading = Reading::of(raw);
    let mode = mode(raw, &mut warnings);
    let patterns = patterns_in::read(raw, &mut doc);
    doc.info = super::info::read(psd, bytes);
    // 32-bit files hold linear light.
    doc.info.linear = doc.depth == crate::depth::Depth::Float;
    doc.info.mode = mode;
    profile(raw, &mut doc, &mut warnings);
    let mut from = None;
    match psd.children.as_ref().filter(|c| !c.is_empty()) {
        Some(children) => {
            let resources = psd.image_resources.as_ref();
            let light = Light {
                angle: resources
                    .and_then(|r| r.global_angle)
                    .map_or(120.0, |a| a as f32),
                altitude: resources
                    .and_then(|r| r.global_altitude)
                    .map_or(30.0, |a| a as f32),
            };
            doc.extras.light = light;
            let mut context = Context {
                raw,
                reading: &reading,
                light,
                patterns,
                inside: smart_in::Inside::new(raw),
                texts: super::text_all_in::Texts::new(raw),
                order: order(raw),
                at: 0,
                ids: Vec::new(),
                warnings: &mut warnings,
            };
            add_layers(&mut doc, None, children, &mut context);
            let (ids, patterns) = (context.ids, context.patterns);
            let opened = context.inside.into_opened();
            comps_in::comps(raw, &ids, &mut doc);
            extras_in::links(raw, &ids, &mut doc);
            from = Some((ids, patterns, opened));
        }
        None if raw.mode == raw::MULTICHANNEL => channels(raw, &mut doc),
        None => {
            // A flattened PSD holds only the composite image.
            let mut layer = Layer::raster(doc.allocate_id(), "Background");
            layer.pixels = crate::tile::Pixels::new(doc.store());
            if !picture::flat(raw, &reading, &mut layer.pixels) {
                warnings.file("The picture in the file could not be read.");
            }
            doc.insert_top(layer);
        }
    }
    doc.active = doc.root().last().copied();
    if matches!(raw.mode, raw::CMYK | raw::LAB) {
        doc.learn(&raw::setting::met());
        // Only now is it known what their colors are.
        let shapes = doc
            .layers()
            .filter(|l| matches!(l.props.kind, LayerKind::Shape(_)));
        for id in shapes.map(|l| l.id).collect::<Vec<_>>() {
            doc.redraw_shape(id);
        }
    }
    doc.match_depth();
    if raw.mode != raw::MULTICHANNEL {
        doc.adopt_psd_background();
        extras_in::channels(raw, &mut doc);
    }
    extras_in::paths(raw, bytes, &mut doc);
    super::slices::read(psd, &mut doc, &mut warnings);
    for (at, text) in raw.block(&anno::KEY).map(anno::read).unwrap_or_default() {
        let id = doc.extras.marks.add_note(at);
        if let Some(note) = doc.extras.marks.notes.iter_mut().find(|n| n.id == id) {
            note.text = text;
        }
    }
    super::guides::read(psd, &mut doc);
    if let Some((ids, patterns, opened)) = from {
        let kept = super::kept_in::read(raw, bytes, &ids, patterns, &opened, &doc);
        doc.extras.kept = Some(kept);
    }
    Ok(Loaded {
        before: None,
        doc,
        warnings: warnings.into_list(),
    })
}

/// Keeps the file's colour profile if it is for the colors the picture has.
fn profile(raw: &Raw, doc: &mut Document, warnings: &mut Warnings) {
    let icc = doc.info.icc.take();
    if matches!(raw.mode, raw::LAB | raw::MULTICHANNEL | raw::BITMAP) {
        return;
    }
    let mut notes = Vec::new();
    let bytes = icc.map(|icc| icc.to_vec());
    doc.info.icc = crate::io::icc::vet(bytes, &doc.info.mode, &mut notes);
    for note in notes {
        warnings.file(&note);
    }
}

fn add_layers(
    doc: &mut Document,
    parent: Option<LayerId>,
    layers: &[PsdLayer],
    context: &mut Context,
) {
    let raw = context.raw;
    for source in layers {
        let id = doc.allocate_id();
        let at = context.order.get(context.at + within(source)).copied();
        // Files with damaged groups can put the two lists out of step.
        let at = at
            .filter(|&i| same_place(source, &raw.layers[i]))
            .or_else(|| raw.layers.iter().position(|l| same_place(source, l)));
        let record = at.and_then(|i| raw.layers.get(i));
        context.ids.extend(at.map(|i| (i, id)));
        let mut layer = import_layer::layer(id, source, record, doc, context);
        let own = matches!(
            layer.props.kind,
            LayerKind::Raster | LayerKind::Text(_) | LayerKind::Smart(_)
        );
        if let (true, Some(record)) = (own, record) {
            layer.pixels = picture::layer(raw, context.reading, record);
            if picture::is_damaged(raw, record) {
                let problem = "A damaged layer lost its pixels";
                context.warnings.layer(problem, &layer.props.name);
            }
        }
        if let (LayerKind::Fill(fill), Some(record)) = (&layer.props.kind, record)
            && raw.is_own()
            && fill.is_noise()
        {
            // It came from Photoshop and was saved here: the pixels are not
            // the ones this program would draw.
            let theirs = picture::layer(raw, context.reading, record);
            if differ(&doc.drawn_fill(fill, (0, 0)), &theirs, doc.canvas()) {
                layer.props.kind = LayerKind::Raster;
                layer.pixels = theirs;
            }
        }
        match (raw.mode, record) {
            (raw::GRAY, _) => one_channel(&mut layer),
            (raw::CMYK, Some(record)) => super::adjust_inks::read(&mut layer, record),
            _ => {}
        }
        let index = doc.siblings(parent).len();
        doc.insert_at(layer, parent, index);
        doc.mask_opened_filters(id);
        if let Some(children) = &source.children {
            add_layers(doc, Some(id), children, context);
        }
        if let Some(record) = record {
            super::anchor::patterns(doc, id, record);
        }
        context.at += 1;
    }
}
