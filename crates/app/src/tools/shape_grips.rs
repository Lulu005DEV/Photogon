//! Where the handles of a shape are and what dragging one does to its box.

use kurbo::{Point, Rect};
use photogon_core::doc::{ShapeKind, ShapeSpec};
use photogon_core::vector::live;

use super::Pointer;

/// Screen distances: taking hold of a handle, turning from just outside a
/// corner, and the least a radius handle sits inside its corner.
pub(super) const REACH: f32 = 8.0;
pub(super) const TURNING: f32 = 24.0;
const INSET: f64 = 14.0;
/// Shapes smaller than this on screen show no radius handles.
const ROOM: f64 = 60.0;

/// What a drag changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    /// Edge or corner: -1, 0 or 1 across and down.
    Size(i8, i8),
    /// The first or second end of a line.
    End(bool),
    Radius(usize),
    Turn,
}

/// The eight handles round a box: -1, 0 or 1 across and down.
pub(crate) const SIZES: [(i8, i8); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
];

pub(super) fn on(b: Rect, h: (i8, i8)) -> Point {
    Point::new(
        b.center().x + b.width() / 2.0 * f64::from(h.0),
        b.center().y + b.height() / 2.0 * f64::from(h.1),
    )
}

/// Half the angle between the two sides that meet at the top corner.
pub(super) fn half_angle(kind: &ShapeKind, b: Rect) -> f64 {
    match kind {
        ShapeKind::Triangle { .. } => (b.width() / 2.0).atan2(b.height()),
        ShapeKind::Polygon { sides, .. } => {
            std::f64::consts::FRAC_PI_2 - std::f64::consts::PI / f64::from((*sides).max(3))
        }
        ShapeKind::Star { points, ratio, .. } => {
            let a = std::f64::consts::PI / f64::from((*points).max(3));
            let r = f64::from(*ratio);
            (r * a.sin()).atan2(1.0 - r * a.cos())
        }
        _ => std::f64::consts::FRAC_PI_4,
    }
}

/// Where the radius handles are, in the shape's own box. `px` is a screen
/// point in units of that box.
pub(super) fn radius_spots(spec: &ShapeSpec, b: Rect, px: f64) -> Vec<Point> {
    if b.width().min(b.height()) < ROOM * px {
        return Vec::new();
    }
    let Some(r) = live::radii(&spec.kind) else {
        return Vec::new();
    };
    let most = b.width().min(b.height()) / 2.0;
    let inset = |r: f32| f64::from(r).max(INSET * px).min(most);
    match spec.kind {
        ShapeKind::Rectangle { .. } | ShapeKind::RoundedRect { .. } => vec![
            Point::new(b.x0 + inset(r[0]), b.y0 + inset(r[0])),
            Point::new(b.x1 - inset(r[1]), b.y0 + inset(r[1])),
            Point::new(b.x1 - inset(r[2]), b.y1 - inset(r[2])),
            Point::new(b.x0 + inset(r[3]), b.y1 - inset(r[3])),
        ],
        _ => {
            let down = f64::from(r[0]) / half_angle(&spec.kind, b).sin().max(0.05);
            let down = down.max(INSET * px).min(b.height() * 0.8);
            vec![Point::new(b.center().x, b.y0 + down)]
        }
    }
}

/// The new box for a handle dragged to `to`, both in the shape's own box.
pub(super) fn sized(b: Rect, h: (i8, i8), to: Point, p: Pointer) -> Rect {
    let mut r = b;
    let least = 1.0;
    match h.0 {
        -1 => r.x0 = to.x.min(b.x1 - least),
        1 => r.x1 = to.x.max(b.x0 + least),
        _ => {}
    }
    match h.1 {
        -1 => r.y0 = to.y.min(b.y1 - least),
        1 => r.y1 = to.y.max(b.y0 + least),
        _ => {}
    }
    if p.alt {
        // From the middle: the other side moves as far the other way.
        let (dx, dy) = ((b.x0 - r.x0) + (r.x1 - b.x1), (b.y0 - r.y0) + (r.y1 - b.y1));
        r = b.inset((dx.max(least - b.width()), dy.max(least - b.height())));
    }
    if p.shift && b.height() > 0.0 && b.width() > 0.0 {
        let (sx, sy) = (r.width() / b.width(), r.height() / b.height());
        let s = match h {
            (0, _) => sy,
            (_, 0) => sx,
            _ => sx.max(sy),
        };
        let (w, t) = (b.width() * s, b.height() * s);
        let hold = |lo: f64, hi: f64, side: i8, size: f64| match side {
            1 if !p.alt => (lo, lo + size),
            -1 if !p.alt => (hi - size, hi),
            _ => {
                let mid = (lo + hi) / 2.0;
                (mid - size / 2.0, mid + size / 2.0)
            }
        };
        let (x0, x1) = hold(b.x0, b.x1, h.0, w);
        let (y0, y1) = hold(b.y0, b.y1, h.1, t);
        r = Rect::new(x0, y0, x1, y1);
    }
    r
}

/// The radii after dragging handle `i` from `from` to `to`.
pub(super) fn rounded(
    spec: &ShapeSpec,
    b: Rect,
    i: usize,
    from: Point,
    to: Point,
    one: bool,
) -> [f32; 4] {
    let old = live::radii(&spec.kind).unwrap_or_default();
    let most = b.width().min(b.height()) / 2.0;
    let box_like = matches!(
        spec.kind,
        ShapeKind::Rectangle { .. } | ShapeKind::RoundedRect { .. }
    );
    if !box_like {
        let by = (to.y - from.y) * half_angle(&spec.kind, b).sin();
        return [(f64::from(old[0]) + by).clamp(0.0, most) as f32; 4];
    }
    let (sx, sy) = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][i.min(3)];
    let by = ((to.x - from.x) * sx + (to.y - from.y) * sy) / 2.0;
    let new = (f64::from(old[i.min(3)]) + by).clamp(0.0, most) as f32;
    let mut out = if one { old } else { [new; 4] };
    out[i.min(3)] = new;
    out
}
