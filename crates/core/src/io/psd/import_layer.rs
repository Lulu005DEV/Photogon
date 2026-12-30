//! Settings of one imported layer, everything except its pixels.

use ag_psd::psd::Layer as PsdLayer;

use super::fx::Notes;
use super::patterns_in::Patterns;
use super::raw::color::Reading;
use super::raw::{Raw, RawLayer};
use super::smart_in::{Inside, smart};
use super::text_all_in::Texts;
use super::{
    Warnings, adjust_in, advanced, blend, effects_in, effects_rest, marks, mask, path_in, shape_in,
};
use crate::doc::{Document, Layer, LayerId, LayerKind, Light, VectorMask};
use crate::tile::Pixels;
use crate::vector::render_shape_in;

/// What every layer of one file shares.
pub struct Context<'a> {
    pub raw: &'a Raw<'a>,
    pub reading: &'a Reading,
    pub light: Light,
    pub patterns: Patterns,
    pub inside: Inside<'a>,
    pub texts: Texts,
    /// The records of layers and groups, and which of them comes next.
    pub order: Vec<usize>,
    pub at: usize,
    /// Each layer with the place of its record.
    pub ids: Vec<(usize, LayerId)>,
    pub warnings: &'a mut Warnings,
}

/// What the layer is, apart from shapes and fills.
fn kind(
    source: &PsdLayer,
    record: Option<&RawLayer>,
    name: &str,
    doc: &mut Document,
    context: &mut Context,
) -> LayerKind {
    let info = &source.additional_info;
    if source.children.is_some() {
        return LayerKind::Group {
            children: Vec::new(),
            expanded: source.opened.unwrap_or(true),
        };
    }
    if let Some(settings) = &info.adjustment {
        return adjust_in::adjustment(settings, record, name, context.warnings)
            .map_or(LayerKind::Raster, |a| LayerKind::Adjustment(Box::new(a)));
    }
    if let Some(text) = &info.text {
        let own = record.and_then(|r| r.block(b"TySh"));
        return super::text_in::spec(text, own, &context.texts, name, context.warnings)
            .map_or(LayerKind::Raster, |spec| LayerKind::Text(Box::new(spec)));
    }
    if let Some(placed) = &info.placed_layer {
        let mut notes = Notes {
            layer: name,
            warnings: context.warnings,
        };
        let (inside, raw) = (&mut context.inside, context.raw);
        return smart(&mut notes, doc, inside, placed, record, raw)
            .map_or(LayerKind::Raster, |spec| LayerKind::Smart(Box::new(spec)));
    }
    LayerKind::Raster
}

/// Density and feather of the vector mask.
fn softness(record: Option<&RawLayer>) -> (f32, f32) {
    let get = |i: usize| record.and_then(|r| r.softness[i]);
    (
        get(2).unwrap_or(1.0) as f32,
        get(3).unwrap_or(0.0).max(0.0) as f32,
    )
}

/// The layer's vector mask, and what it is a shape or a fill of.
fn outline(
    source: &PsdLayer,
    record: Option<&RawLayer>,
    doc: &mut Document,
    layer: &mut Layer,
    context: &mut Context,
) {
    let info = &source.additional_info;
    let name = layer.props.name.clone();
    let mut notes = Notes {
        layer: &name,
        warnings: context.warnings,
    };
    let size = (doc.width as f32, doc.height as f32);
    let vector = info.vector_mask.as_ref();
    let path = vector.and_then(|v| path_in::path(v, size));
    let (density, feather) = softness(record);
    let plain = vector.is_some_and(|v| v.invert != Some(true) && v.disable != Some(true));
    let own = context.raw.is_own();
    let content = record.and_then(|r| shape_in::content(&mut notes, &context.patterns, r, own));
    let shape = plain && density >= 1.0 && feather <= 0.0;
    if let (Some(path), Some(content), Some(record), true) = (&path, &content, record, shape)
        && !path.is_empty()
    {
        let content = content.clone();
        let spec = shape_in::shape(&mut notes, &context.patterns, info, record, content, path);
        let drawn = render_shape_in(&spec, &doc.extras.patterns);
        layer.pixels = Pixels::from_u8(drawn, doc.depth);
        layer.props.kind = LayerKind::Shape(Box::new(spec));
        return;
    }
    if let Some(fill) = content {
        layer.props.kind = LayerKind::Fill(Box::new(fill));
    }
    let Some(vector) = vector else {
        return;
    };
    if vector.invert == Some(true) {
        notes.add("An inverted vector mask is not kept");
        return;
    }
    let full = vector.fill_starts_with_all_pixels == Some(true);
    layer.props.vector_mask = path.map(|path| {
        Box::new(VectorMask {
            path,
            hide: !full,
            disabled: vector.disable == Some(true),
            density: density.clamp(0.0, 1.0),
            feather,
        })
    });
}

pub fn layer(
    id: LayerId,
    source: &PsdLayer,
    record: Option<&RawLayer>,
    doc: &mut Document,
    context: &mut Context,
) -> Layer {
    let info = &source.additional_info;
    let name = info.name.clone().unwrap_or_else(|| "Layer".into());
    let kind = kind(source, record, &name, doc, context);
    let mut layer = Layer::new(id, name.clone(), kind);
    layer.props.opacity = source.opacity.unwrap_or(1.0).clamp(0.0, 1.0) as f32;
    layer.props.visible = !source.hidden.unwrap_or(false);
    layer.props.clipped = source.clipping.unwrap_or(false);
    marks::from_psd(source, &mut layer);
    advanced::from_psd(
        source,
        record,
        context.raw.mode == super::raw::CMYK,
        &mut layer,
    );
    super::artboard::from_psd(source, &mut layer);
    if let Some(mode) = source.blend_mode {
        match blend::from_psd(mode) {
            Some(mode) => layer.props.blend = mode,
            None => context
                .warnings
                .layer("An unknown blend mode was set to Normal", &name),
        }
    }
    let vector = info.vector_mask.is_some();
    if let Some(record) = record {
        mask::from_psd(context.raw, record, vector, &mut layer);
    }
    if matches!(layer.props.kind, LayerKind::Raster) || vector {
        outline(source, record, doc, &mut layer, context);
    }
    if let Some(effects) = &info.effects {
        let mut fx = effects_in::effects(effects, context.light, &name, context.warnings);
        let block = record.and_then(|r| r.block(b"lfx2").or_else(|| r.block(b"lmfx")));
        if let Some(block) = block {
            let mut notes = Notes {
                layer: &name,
                warnings: context.warnings,
            };
            effects_rest::complete(&mut notes, &mut fx, effects, block, &context.patterns);
        }
        layer.props.effects = fx;
    }
    layer
}
