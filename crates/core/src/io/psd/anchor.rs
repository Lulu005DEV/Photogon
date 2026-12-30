//! Where patterns start. Photoshop counts from a point it keeps with each
//! layer; Photogon from the corner of what the pattern fills. The difference
//! goes into the pattern's offset, so it lies where it did.

use super::raw::{Cursor, RawLayer};
use crate::doc::{Document, Layer, LayerId, LayerKind, StrokeFill};
use crate::fill::{Fill, PatternFill};
use crate::geom::IRect;
use crate::tile::Pixels;
use crate::vector::{render_shape_in, shape_path};

pub type Point = (f64, f64);

/// The point in a layer's `fxrp` block.
pub fn reference(block: &[u8]) -> Option<Point> {
    let mut c = Cursor::new(block);
    let (x, y) = (c.f64()?, c.f64()?);
    (x.abs() < 1e6 && y.abs() < 1e6).then_some((x, y))
}

/// Every pattern of a layer that goes along with it, and the corner of what
/// it fills. `bounds` are those of what is on the layer.
fn each(
    layer: &mut Layer,
    canvas: IRect,
    bounds: IRect,
    mut change: impl FnMut(&mut PatternFill, IRect),
) {
    let mut one = |p: &mut PatternFill, corner: IRect| {
        if !p.unlinked {
            change(p, corner);
        }
    };
    match &mut layer.props.kind {
        LayerKind::Fill(fill) => {
            if let Fill::Pattern(p) = fill.as_mut() {
                one(p, canvas);
            }
        }
        LayerKind::Shape(spec) => {
            let box_of = |spread: f32| {
                shape_path(spec).map(|p| crate::vector::pixel_rect(p.bounds(), spread))
            };
            let wide = spec.stroke.map_or(0.0, |s| s.width / 2.0);
            let (inside, band) = (box_of(0.0), box_of(wide));
            if let (Some(rect), Some(Fill::Pattern(p))) = (inside, &mut spec.paint) {
                one(p, rect);
            }
            if let (Some(rect), Some(Fill::Pattern(p))) = (band, &mut spec.stroke_paint) {
                one(p, rect);
            }
        }
        _ => {}
    }
    let fx = &mut layer.props.effects;
    if let Some(o) = &mut fx.pattern_overlay {
        one(&mut o.pattern, bounds);
    }
    for line in &mut fx.stroke {
        if let StrokeFill::Pattern(p) = &mut line.fill {
            one(p, bounds);
        }
    }
    if let Some(t) = fx.bevel.as_mut().and_then(|b| b.texture.as_mut()) {
        one(&mut t.pattern, bounds);
    }
}

fn whole(v: f64) -> i32 {
    (v + 0.5).floor() as i32
}

/// Moves the patterns of a layer that is in the document already.
pub fn patterns(doc: &mut Document, id: LayerId, record: &RawLayer) {
    let Some(from) = record.block(b"fxrp").and_then(reference) else {
        return;
    };
    let (canvas, bounds) = (doc.canvas(), doc.content_bounds(id));
    let (tiles, depth) = (doc.extras.patterns.clone(), doc.depth);
    let Some(layer) = doc.layer_mut(id) else {
        return;
    };
    each(layer, canvas, bounds, |p, corner| {
        p.phase.0 += whole(from.0) - corner.x;
        p.phase.1 += whole(from.1) - corner.y;
    });
    if let LayerKind::Shape(spec) = &layer.props.kind {
        let tiled = |f: &Option<Fill>| matches!(f, Some(Fill::Pattern(_)));
        if tiled(&spec.paint) || tiled(&spec.stroke_paint) {
            layer.pixels = Pixels::from_u8(render_shape_in(spec, &tiles), depth);
        }
    }
}

/// The layer with its patterns as the file has them, counted from `from`.
pub fn outward(doc: &Document, layer: &Layer, from: Point) -> Layer {
    let mut out = layer.clone();
    let bounds = doc.content_bounds(layer.id);
    each(&mut out, doc.canvas(), bounds, |p, corner| {
        p.phase.0 -= whole(from.0) - corner.x;
        p.phase.1 -= whole(from.1) - corner.y;
    });
    out
}
