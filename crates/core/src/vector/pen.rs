//! What a pen path can become: a selection, paint, or a shape layer.

use tiny_skia::FillRule;

use super::path_ops::{kind_of, outline};
use super::{drawn_shape, paint, render_shape_in};
use crate::blend::BlendMode;
use crate::color::{Rgba8, to_f32};
use crate::depth::Px;
use crate::doc::{
    Document, IDENTITY, Layer, LayerId, LayerKind, PenPath, ShapeSpec, StrokeStyle, both,
};
use crate::geom::IRect;
use crate::paint::{blend_with, can_paint, selection_weights};
use crate::select::{self, SelectOp, fill_path};
use crate::tile::Plane;

/// A shape description tracing the path in canvas coordinates.
fn spec(path: &PenPath, fill: Option<Rgba8>, stroke: Option<StrokeStyle>) -> ShapeSpec {
    ShapeSpec {
        kind: kind_of(path),
        width: 0.0,
        height: 0.0,
        fill,
        stroke,
        transform: IDENTITY,
        paint: None,
        stroke_paint: None,
    }
}

pub fn to_selection(doc: &mut Document, path: &PenPath, op: SelectOp, feather: f32) -> bool {
    to_selection_with(doc, path, op, feather, true)
}

pub fn to_selection_with(
    doc: &mut Document,
    path: &PenPath,
    op: SelectOp,
    feather: f32,
    anti_alias: bool,
) -> bool {
    let Some(outline) = outline(path) else {
        return false;
    };
    let shape = fill_path(&outline, doc.canvas(), anti_alias);
    select::apply(doc, shape, op, feather);
    true
}

/// Gives layer `id` a pixel mask that shows only what lies inside `path`. A
/// layer that has a mask keeps it, narrowed to the path. For a mask that stays
/// a path, see `doc::vector_mask`.
pub fn to_mask(doc: &mut Document, id: LayerId, path: &PenPath) -> bool {
    let Some(outline) = outline(path) else {
        return false;
    };
    let cover = fill_path(&outline, doc.canvas(), true);
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    let (dx, dy) = layer.props.offset;
    let mut shape: Plane<u8> = Plane::new(0);
    if !cover.rect.is_empty() {
        shape.write_rect(cover.rect.translate(-dx, -dy), &cover.data);
    }
    layer.mask = Some(both(layer.mask.take(), shape));
    layer.props.mask_disabled = false;
    true
}

/// How a shape is painted onto a pixel layer.
#[derive(Clone, Copy, Debug)]
pub struct PaintAs {
    pub opacity: f32,
    pub blend: BlendMode,
    pub anti_alias: bool,
}

/// Paints a shape onto a pixel layer, inside the selection.
pub fn paint_shape(doc: &mut Document, id: LayerId, spec: &ShapeSpec, how: PaintAs) -> bool {
    let mut ink = render_shape_in(spec, &doc.extras.patterns);
    if !how.anti_alias {
        let area = ink.alpha_bounds();
        ink.update_rect(area, |_, _, c| {
            [c[0], c[1], c[2], if c[3] < 128 { 0 } else { 255 }]
        });
    }
    composite_as(doc, id, &ink, how)
}

/// Paints a rendered plane over a pixel layer, honouring the selection.
fn composite_onto(doc: &mut Document, id: LayerId, ink: &Plane<Rgba8>, opacity: f32) -> bool {
    let how = PaintAs {
        opacity,
        blend: BlendMode::Normal,
        anti_alias: true,
    };
    composite_as(doc, id, ink, how)
}

fn composite_as(doc: &mut Document, id: LayerId, ink: &Plane<Rgba8>, how: PaintAs) -> bool {
    let rect = ink.alpha_bounds().intersect(doc.canvas());
    if rect.is_empty() || !can_paint(doc, id) {
        return false;
    }
    doc.on_sheets(|doc| lay_ink(doc, id, (ink, rect), how))
}

fn lay_ink(
    doc: &mut Document,
    id: LayerId,
    (ink, rect): (&Plane<Rgba8>, IRect),
    how: PaintAs,
) -> bool {
    let (own, lay) = (doc.own(), doc.lay());
    let weights = selection_weights(doc, rect);
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    let source: Vec<Px> = ink.read_rect(rect).into_iter().map(to_f32).collect();
    let source = own.colors(source);
    let mut pixels = layer.read_canvas(rect);
    for (i, px) in pixels.iter_mut().enumerate() {
        let amount = f32::from(weights[i]) / 255.0 * how.opacity;
        *px = blend_with(*px, source[i], amount, (how.blend, lay));
    }
    layer.write_painted(rect, &pixels);
    true
}

pub fn fill(doc: &mut Document, id: LayerId, path: &PenPath, color: Rgba8, opacity: f32) -> bool {
    let Some(outline) = outline(path) else {
        return false;
    };
    let ink = paint(&outline, Some((color, FillRule::Winding)), None);
    composite_onto(doc, id, &ink, opacity)
}

pub fn stroke(
    doc: &mut Document,
    id: LayerId,
    path: &PenPath,
    line: StrokeStyle,
    opacity: f32,
) -> bool {
    let Some(outline) = outline(path) else {
        return false;
    };
    let ink = paint(&outline, None, Some(line));
    composite_onto(doc, id, &ink, opacity)
}

/// Adds an editable shape layer with the path's outline.
pub fn to_shape_layer(doc: &mut Document, path: &PenPath, fill: Rgba8) -> Option<LayerId> {
    if path.is_empty() {
        return None;
    }
    to_shape_layer_as(doc, path, spec(path, Some(fill), None))
}

/// The same with the fill and stroke of `look`.
pub fn to_shape_layer_as(doc: &mut Document, path: &PenPath, look: ShapeSpec) -> Option<LayerId> {
    if path.is_empty() {
        return None;
    }
    let shape = ShapeSpec {
        kind: kind_of(path),
        ..look
    };
    let name = doc.unique_name("Shape");
    let mut layer = Layer::new(
        doc.allocate_id(),
        name,
        LayerKind::Shape(Box::new(shape.clone())),
    );
    layer.pixels = drawn_shape(doc, &shape);
    Some(doc.insert_above_active(layer))
}
