//! Outlines and pictures of shape layers.

use tiny_skia::{FillRule, Path};

use super::combine::combined_path;
use super::outline::kind_path;
use super::{Look, arrow, paint_look, to_skia};
use crate::color::Rgba8;
use crate::doc::{ShapeKind, ShapeSpec};
use crate::fill::{Fill, Pattern};
use crate::geom::IRect;
use crate::tile::Plane;

/// The outline in layer coordinates, or None if it encloses nothing.
pub fn shape_path(spec: &ShapeSpec) -> Option<Path> {
    let path = match &spec.kind {
        ShapeKind::Combined { parts } => combined_path(parts)?,
        kind => kind_path(kind, spec.width, spec.height)?,
    };
    path.transform(to_skia(spec.transform))
}

pub fn render_shape(spec: &ShapeSpec) -> Plane<Rgba8> {
    render_shape_in(spec, &[])
}

/// Like `render_shape`, with the document's patterns for pattern fills.
pub fn render_shape_in(spec: &ShapeSpec, patterns: &[Pattern]) -> Plane<Rgba8> {
    with_look(spec, patterns, paint_look).unwrap_or_else(|| Plane::new([0; 4]))
}

/// The boxes the gradients and patterns of the fill and the stroke are laid
/// out in.
pub(super) fn paint_boxes(spec: &ShapeSpec) -> (IRect, IRect) {
    with_look(spec, &[], |path, look| look.boxes(path)).unwrap_or((IRect::EMPTY, IRect::EMPTY))
}

/// Hands on the outline of a shape and how it is painted.
fn with_look<R>(
    spec: &ShapeSpec,
    patterns: &[Pattern],
    then: impl FnOnce(&Path, &Look) -> R,
) -> Option<R> {
    let mut path = shape_path(spec)?;
    // Stroke width follows the overall scale of the transform.
    let [a, b, c, d, ..] = spec.transform;
    let scale = (a * d - b * c).abs().sqrt() as f32;
    let stroke = spec.stroke.map(|s| crate::doc::StrokeStyle {
        width: s.width * scale,
        ..s
    });
    let mut heads = None;
    if let (ShapeKind::Arrow { heads: look }, Some(s)) = (&spec.kind, spec.stroke) {
        let parts = arrow::parts(look, spec.width, spec.height, s.width);
        let placed = |p: Option<Path>| p.and_then(|p| p.transform(to_skia(spec.transform)));
        heads = placed(parts.heads);
        path = placed(parts.shaft).unwrap_or(path);
    }
    let look = Look {
        fill: spec.fill.filter(|_| !spec.is_line()),
        paint: spec.paint.as_ref().filter(|f| !matches!(f, Fill::Solid(_))),
        rule: match spec.kind {
            ShapeKind::Path { holes: true, .. } => FillRule::EvenOdd,
            _ => FillRule::Winding,
        },
        stroke,
        stroke_paint: spec.stroke_paint.as_ref(),
        heads: heads.as_ref(),
        patterns,
    };
    Some(then(&path, &look))
}
