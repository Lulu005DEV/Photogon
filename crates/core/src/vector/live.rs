//! Changing the size, place and angle of a shape layer while it stays the
//! shape it is: corner radii and stroke widths keep their size.

use kurbo::{Affine, Point, Rect, Vec2};

use super::combine::combined_path;
use super::outline::kind_path;
use super::shape_path;
use crate::doc::{Matrix, ShapeKind, ShapeSpec};

/// The least width and height a shape is given.
const LEAST: f64 = 1.0;

/// What the Properties panel and the options bar show, in the coordinates
/// of the layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Numbers {
    pub w: f64,
    pub h: f64,
    /// Top left of what the outline covers.
    pub x: f64,
    pub y: f64,
    /// Degrees, clockwise.
    pub angle: f64,
}

fn affine(m: Matrix) -> Affine {
    Affine::new(m)
}

/// Shapes drawn from a width and height, as opposed to a list of points.
fn has_size(kind: &ShapeKind) -> bool {
    !matches!(kind, ShapeKind::Path { .. } | ShapeKind::Combined { .. })
}

/// The box the shape sits in before its transform.
pub fn local_box(spec: &ShapeSpec) -> Option<Rect> {
    if has_size(&spec.kind) {
        let (w, h) = (f64::from(spec.width), f64::from(spec.height));
        return Some(Rect::new(0.0, 0.0, w, h));
    }
    let path = match &spec.kind {
        ShapeKind::Combined { parts } => combined_path(parts)?,
        kind => kind_path(kind, spec.width, spec.height)?,
    };
    let b = path.bounds();
    let side = |v: f32| f64::from(v);
    Some(Rect::new(
        side(b.left()),
        side(b.top()),
        side(b.right()),
        side(b.bottom()),
    ))
}

/// Gives the shape the box `to` in place of the box `from` it has now, both
/// measured before its transform.
pub fn resize(spec: &mut ShapeSpec, from: Rect, to: Rect) {
    let (w, h) = (to.width().max(LEAST), to.height().max(LEAST));
    let map = if has_size(&spec.kind) {
        (spec.width, spec.height) = (w as f32, h as f32);
        Affine::translate((to.x0, to.y0))
    } else {
        let grow =
            Affine::scale_non_uniform(w / from.width().max(1e-6), h / from.height().max(1e-6));
        Affine::translate((to.x0, to.y0)) * grow * Affine::translate((-from.x0, -from.y0))
    };
    spec.transform = (affine(spec.transform) * map).as_coeffs();
}

/// Turns the shape by `degrees` about `about`, in layer coordinates.
pub fn turn(spec: &mut ShapeSpec, degrees: f64, about: Point) {
    let map = Affine::rotate_about(degrees.to_radians(), about);
    spec.transform = (map * affine(spec.transform)).as_coeffs();
}

pub fn shift(spec: &mut ShapeSpec, by: Vec2) {
    spec.transform = (Affine::translate(by) * affine(spec.transform)).as_coeffs();
}

/// The middle of the shape, in layer coordinates.
pub fn middle(spec: &ShapeSpec) -> Option<Point> {
    Some(affine(spec.transform) * local_box(spec)?.center())
}

/// How many layer pixels one local pixel is, across and down.
fn scales(spec: &ShapeSpec) -> (f64, f64) {
    let [a, b, c, d, ..] = spec.transform;
    (a.hypot(b).max(1e-6), c.hypot(d).max(1e-6))
}

pub fn numbers(spec: &ShapeSpec) -> Option<Numbers> {
    let inner = local_box(spec)?;
    let (sx, sy) = scales(spec);
    let outer = shape_path(spec)?.bounds();
    let [a, b, ..] = spec.transform;
    Some(Numbers {
        w: inner.width().abs() * sx,
        h: inner.height().abs() * sy,
        x: f64::from(outer.left()),
        y: f64::from(outer.top()),
        angle: b.atan2(a).to_degrees(),
    })
}

/// Makes the shape match `to`. The top left stays where it is unless X or Y
/// changed; the angle turns about the middle.
pub fn set_numbers(spec: &mut ShapeSpec, to: Numbers) {
    let (Some(now), Some(inner)) = (numbers(spec), local_box(spec)) else {
        return;
    };
    let (sx, sy) = scales(spec);
    if to.w != now.w || to.h != now.h {
        let flat = |v: f64| if v.abs() < 1e-9 { 0.0 } else { v };
        if spec.is_line() {
            let grow = |v: f64, to: f64| flat(v).signum() * if flat(v) == 0.0 { 0.0 } else { to };
            spec.width = grow(inner.width(), to.w / sx) as f32;
            spec.height = grow(inner.height(), to.h / sy) as f32;
        } else {
            let (w, h) = (to.w.max(LEAST) / sx, to.h.max(LEAST) / sy);
            let next = Rect::new(inner.x0, inner.y0, inner.x0 + w, inner.y0 + h);
            resize(spec, inner, next);
        }
    }
    if (to.angle - now.angle).abs() > 1e-9
        && let Some(at) = middle(spec)
    {
        turn(spec, to.angle - now.angle, at);
    }
    let (want_x, want_y) = (to.x != now.x, to.y != now.y);
    let sized = to.w != now.w || to.h != now.h;
    if want_x || want_y || sized && to.angle == now.angle {
        let Some(after) = numbers(spec) else { return };
        shift(spec, Vec2::new(to.x - after.x, to.y - after.y));
    }
}

/// The corner radii of a shape that has any: top left, top right, bottom
/// right, bottom left for a rectangle, one number four times otherwise.
pub fn radii(kind: &ShapeKind) -> Option<[f32; 4]> {
    match kind {
        ShapeKind::Rectangle { radius }
        | ShapeKind::Triangle { radius }
        | ShapeKind::Polygon { radius, .. }
        | ShapeKind::Star { radius, .. } => Some([*radius; 4]),
        ShapeKind::RoundedRect { radii } => Some(*radii),
        _ => None,
    }
}

pub fn set_radii(kind: &mut ShapeKind, to: [f32; 4]) {
    let to = to.map(|r| r.max(0.0));
    match kind {
        ShapeKind::Rectangle { .. } | ShapeKind::RoundedRect { .. } => {
            *kind = if to.iter().all(|&r| r == to[0]) {
                ShapeKind::Rectangle { radius: to[0] }
            } else {
                ShapeKind::RoundedRect { radii: to }
            };
        }
        ShapeKind::Triangle { radius }
        | ShapeKind::Polygon { radius, .. }
        | ShapeKind::Star { radius, .. } => *radius = to[0],
        _ => {}
    }
}
