//! Adding, subtracting and intersecting shapes. Outlines are flattened to
//! polygons (curves cut into pieces finer than a tenth of a pixel), combined
//! by `i_overlay` and turned back into one path.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use kurbo::{PathEl, Point};
use tiny_skia::{Path, PathBuilder, PathSegment};

use super::outline::kind_path;
use super::{drawn_shape, to_skia};
use crate::doc::{CombineOp, Document, LayerId, LayerKind, ShapeKind, ShapePart, ShapeSpec};

type Polygons = Vec<Vec<[f64; 2]>>;

/// Flattening error, in pixels.
const TOLERANCE: f64 = 0.1;

fn point(p: tiny_skia::Point) -> Point {
    Point::new(f64::from(p.x), f64::from(p.y))
}

/// The closed outlines of `path`, curves flattened.
fn polygons(path: &Path) -> Polygons {
    let elements = path.segments().map(|s| match s {
        PathSegment::MoveTo(p) => PathEl::MoveTo(point(p)),
        PathSegment::LineTo(p) => PathEl::LineTo(point(p)),
        PathSegment::QuadTo(a, b) => PathEl::QuadTo(point(a), point(b)),
        PathSegment::CubicTo(a, b, c) => PathEl::CurveTo(point(a), point(b), point(c)),
        PathSegment::Close => PathEl::ClosePath,
    });
    let mut out: Polygons = Vec::new();
    let mut current: Vec<[f64; 2]> = Vec::new();
    let mut flush = |current: &mut Vec<[f64; 2]>| {
        if current.len() >= 3 {
            out.push(std::mem::take(current));
        } else {
            current.clear();
        }
    };
    kurbo::flatten(elements, TOLERANCE, |el| match el {
        PathEl::MoveTo(p) => {
            flush(&mut current);
            current.push([p.x, p.y]);
        }
        PathEl::LineTo(p) => current.push([p.x, p.y]),
        PathEl::ClosePath => flush(&mut current),
        _ => {}
    });
    flush(&mut current);
    out
}

fn rule(op: CombineOp) -> OverlayRule {
    match op {
        CombineOp::Add => OverlayRule::Union,
        CombineOp::Subtract => OverlayRule::Difference,
        CombineOp::Intersect => OverlayRule::Intersect,
        CombineOp::Exclude => OverlayRule::Xor,
    }
}

fn flatten_shapes(shapes: Vec<Vec<Vec<[f64; 2]>>>) -> Polygons {
    shapes.into_iter().flatten().collect()
}

/// The part's outline in layer coordinates, its own overlaps settled.
fn part_polygons(part: &ShapePart) -> Polygons {
    let own = kind_path(&part.kind, part.width, part.height)
        .and_then(|p| p.transform(to_skia(part.transform)))
        .map(|p| polygons(&p))
        .unwrap_or_default();
    let rule = match part.kind {
        ShapeKind::Path { holes: true, .. } => FillRule::EvenOdd,
        _ => FillRule::NonZero,
    };
    let none: Polygons = Vec::new();
    flatten_shapes(own.overlay(&none, OverlayRule::Union, rule))
}

/// The outline of the parts combined in order, or `None` if nothing is left.
pub fn combined_path(parts: &[ShapePart]) -> Option<Path> {
    let mut acc: Option<Polygons> = None;
    for part in parts {
        let next = part_polygons(part);
        acc = Some(match acc {
            None => next,
            Some(before) => flatten_shapes(before.overlay(&next, rule(part.op), FillRule::NonZero)),
        });
    }
    let mut b = PathBuilder::new();
    for contour in acc? {
        for (i, p) in contour.iter().enumerate() {
            if i == 0 {
                b.move_to(p[0] as f32, p[1] as f32);
            } else {
                b.line_to(p[0] as f32, p[1] as f32);
            }
        }
        b.close();
    }
    b.finish()
}

/// A shape layer's description as one part, placed by its own matrix and
/// the layer's offset.
pub fn as_part(spec: &ShapeSpec, offset: (i32, i32), op: CombineOp) -> ShapePart {
    let shift = kurbo::Affine::translate((f64::from(offset.0), f64::from(offset.1)));
    ShapePart {
        op,
        kind: spec.kind.clone(),
        width: spec.width,
        height: spec.height,
        transform: (shift * kurbo::Affine::new(spec.transform)).as_coeffs(),
    }
}

/// `base` with `part` joined on. Style and fill stay `base`'s. The result
/// is placed in canvas coordinates, so its own matrix is the identity.
pub fn join(base: &ShapeSpec, base_offset: (i32, i32), part: ShapePart) -> ShapeSpec {
    let mut parts = match &base.kind {
        ShapeKind::Combined { parts } => {
            let shift =
                kurbo::Affine::translate((f64::from(base_offset.0), f64::from(base_offset.1)))
                    * kurbo::Affine::new(base.transform);
            parts
                .iter()
                .map(|p| ShapePart {
                    transform: (shift * kurbo::Affine::new(p.transform)).as_coeffs(),
                    ..p.clone()
                })
                .collect()
        }
        _ => vec![as_part(base, base_offset, CombineOp::Add)],
    };
    parts.push(part);
    ShapeSpec {
        kind: ShapeKind::Combined { parts },
        width: 0.0,
        height: 0.0,
        transform: crate::doc::IDENTITY,
        ..base.clone()
    }
}

/// Joins shape layer `id` onto the shape layer just below it in the same
/// group, by `op`. The lower layer keeps its name and style and becomes the
/// combined shape; `id` goes. Returns the lower layer's id, or `None` if
/// either layer is not an unlocked shape.
pub fn merge_below(doc: &mut Document, id: LayerId, op: CombineOp) -> Option<LayerId> {
    let siblings = doc.siblings(doc.parent_of(id));
    let at = siblings.iter().position(|&s| s == id)?;
    let below = *siblings.get(at.checked_sub(1)?)?;
    let shape_of = |doc: &Document, id: LayerId| {
        let layer = doc.layer(id)?;
        match &layer.props.kind {
            LayerKind::Shape(s) if !layer.props.locks.pixels => {
                Some((s.as_ref().clone(), layer.props.offset))
            }
            _ => None,
        }
    };
    let (upper, upper_offset) = shape_of(doc, id)?;
    let (lower, lower_offset) = shape_of(doc, below)?;
    let merged = join(&lower, lower_offset, as_part(&upper, upper_offset, op));
    let pixels = drawn_shape(doc, &merged);
    let layer = doc.layer_mut(below)?;
    layer.props.kind = LayerKind::Shape(Box::new(merged));
    layer.props.offset = (0, 0);
    layer.pixels = pixels;
    doc.remove(id);
    doc.active = Some(below);
    Some(below)
}
