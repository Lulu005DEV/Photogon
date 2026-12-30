//! Where text sits on the canvas.

use kurbo::{Affine, Point};
use photogon_core::doc::TextSpec;
use photogon_core::text::{Along, Layout};
use photogon_core::{Document, Layer, LayerId, LayerKind};

use crate::fonts::Fonts;

/// The map from a text layer's layout space to canvas pixels.
pub fn to_canvas(layer: &Layer, spec: &TextSpec) -> Affine {
    let (dx, dy) = layer.props.offset;
    Affine::translate((f64::from(dx), f64::from(dy))) * Affine::new(spec.transform)
}

/// A canvas point in layout space (the point itself if the map is flat).
pub fn to_layout(layer: &Layer, spec: &TextSpec, x: f32, y: f32) -> (f32, f32) {
    let map = to_canvas(layer, spec);
    if map.determinant().abs() < 1e-9 {
        return (x, y);
    }
    let p = map.inverse() * Point::new(f64::from(x), f64::from(y));
    (p.x as f32, p.y as f32)
}

/// The place of the straight layout under a canvas point, wherever the line
/// of the text runs.
pub fn to_place(layer: &Layer, spec: &TextSpec, layout: &Layout, x: f32, y: f32) -> (f32, f32) {
    let (x, y) = to_layout(layer, spec, x, y);
    match Along::of(spec, layout) {
        Some(along) => along.back(Point::new(f64::from(x), f64::from(y))),
        None => (x, y),
    }
}

/// The topmost visible text layer under the point. A paragraph box counts
/// as a whole, not only where its letters are.
pub fn text_at(doc: &Document, fonts: &Fonts, x: i32, y: i32) -> Option<LayerId> {
    doc.rows()
        .iter()
        .filter_map(|r| doc.layer(r.id))
        .filter(|l| l.props.visible)
        .find(|l| {
            let LayerKind::Text(spec) = &l.props.kind else {
                return false;
            };
            if l.pixel_bounds().inflate(4).contains(x, y) {
                return true;
            }
            if spec.box_width.is_none() {
                return false;
            }
            let (lx, ly) = to_layout(l, spec, x as f32, y as f32);
            let area = fonts.library().layout(spec).frame(spec);
            (area.x0 - 4.0..=area.x1 + 4.0).contains(&lx)
                && (area.y0 - 4.0..=area.y1 + 4.0).contains(&ly)
        })
        .map(|l| l.id)
}
