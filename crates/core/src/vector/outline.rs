//! The outline of each kind of shape, in a box from (0, 0) to (w, h).

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use tiny_skia::{Path, PathBuilder, Rect};

use crate::doc::{PathCmd, ShapeKind};

/// How far a Bézier control point sits for a quarter circle.
const KAPPA: f32 = 0.552_284_8;

type P = (f32, f32);

/// An ellipse of four curves, as Photoshop draws it.
pub(crate) fn oval(b: &mut PathBuilder, r: Rect) {
    let (x, y) = ((r.left() + r.right()) / 2.0, (r.top() + r.bottom()) / 2.0);
    let (hx, hy) = (r.width() / 2.0 * KAPPA, r.height() / 2.0 * KAPPA);
    b.move_to(x, r.top());
    b.cubic_to(x + hx, r.top(), r.right(), y - hy, r.right(), y);
    b.cubic_to(r.right(), y + hy, x + hx, r.bottom(), x, r.bottom());
    b.cubic_to(x - hx, r.bottom(), r.left(), y + hy, r.left(), y);
    b.cubic_to(r.left(), y - hy, x - hx, r.top(), x, r.top());
    b.close();
}

/// Corners with their own radius, clockwise from the top left.
pub fn rounded_rect(b: &mut PathBuilder, w: f32, h: f32, radii: [f32; 4]) {
    // Neighbouring corners may not use more than their shared side.
    let mut r = radii.map(|v| v.max(0.0));
    let (top, right, bottom, left) = (w, h, w, h);
    let fit = |a: f32, c: f32, side: f32| {
        if a + c > side && a + c > 0.0 {
            side / (a + c)
        } else {
            1.0
        }
    };
    let k = fit(r[0], r[1], top)
        .min(fit(r[1], r[2], right))
        .min(fit(r[2], r[3], bottom))
        .min(fit(r[3], r[0], left));
    r = r.map(|v| v * k);
    let [tl, tr, br, bl] = r;
    let c = |v: f32| v * (1.0 - KAPPA);
    b.move_to(tl, 0.0);
    b.line_to(w - tr, 0.0);
    b.cubic_to(w - c(tr), 0.0, w, c(tr), w, tr);
    b.line_to(w, h - br);
    b.cubic_to(w, h - c(br), w - c(br), h, w - br, h);
    b.line_to(bl, h);
    b.cubic_to(c(bl), h, 0.0, h - c(bl), 0.0, h - bl);
    b.line_to(0.0, tl);
    b.cubic_to(0.0, c(tl), c(tl), 0.0, tl, 0.0);
    b.close();
}

/// A closed polygon whose corners are rounded by `radii` (one per vertex).
pub fn fillet(b: &mut PathBuilder, points: &[P], radii: &[f32]) {
    let n = points.len();
    let mut first = true;
    for i in 0..n {
        let (prev, v, next) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
        let to = |a: P| (a.0 - v.0, a.1 - v.1);
        let (a, c) = (to(prev), to(next));
        let (la, lc) = (a.0.hypot(a.1), c.0.hypot(c.1));
        let r = radii.get(i).copied().unwrap_or(0.0);
        let cos = (a.0 * c.0 + a.1 * c.1) / (la * lc).max(1e-9);
        let theta = cos.clamp(-1.0, 1.0).acos();
        if r <= 0.0 || theta < 1e-3 || (PI - theta) < 1e-3 {
            if first {
                b.move_to(v.0, v.1);
            } else {
                b.line_to(v.0, v.1);
            }
            first = false;
            continue;
        }
        // How far along each edge the curve starts, kept to half an edge so
        // that neighbouring curves never overlap.
        let d = (r / (theta / 2.0).tan()).min(la / 2.0).min(lc / 2.0);
        let (p1, p2) = (
            (v.0 + a.0 / la * d, v.1 + a.1 / la * d),
            (v.0 + c.0 / lc * d, v.1 + c.1 / lc * d),
        );
        // Handle length for a circular arc turning through `PI - theta`.
        let handle = 4.0 / 3.0 * ((PI - theta) / 4.0).tan() * (theta / 2.0).tan();
        let h1 = (p1.0 + (v.0 - p1.0) * handle, p1.1 + (v.1 - p1.1) * handle);
        let h2 = (p2.0 + (v.0 - p2.0) * handle, p2.1 + (v.1 - p2.1) * handle);
        if first {
            b.move_to(p1.0, p1.1);
        } else {
            b.line_to(p1.0, p1.1);
        }
        first = false;
        b.cubic_to(h1.0, h1.1, h2.0, h2.1, p2.0, p2.1);
    }
    b.close();
}

/// Corner points of a regular polygon inscribed in the box, first one up.
pub fn polygon_points(sides: u32, w: f32, h: f32) -> Vec<P> {
    let n = sides.clamp(3, 100);
    (0..n)
        .map(|i| {
            let angle = i as f32 / n as f32 * TAU - FRAC_PI_2;
            (w / 2.0 * (1.0 + angle.cos()), h / 2.0 * (1.0 + angle.sin()))
        })
        .collect()
}

fn star_points(points: u32, ratio: f32, w: f32, h: f32) -> Vec<P> {
    let n = points.clamp(3, 100);
    let ratio = ratio.clamp(0.05, 0.99);
    (0..n * 2)
        .map(|i| {
            let reach = if i % 2 == 0 { 1.0 } else { ratio };
            let angle = i as f32 / (n * 2) as f32 * TAU - FRAC_PI_2;
            (
                w / 2.0 * (1.0 + reach * angle.cos()),
                h / 2.0 * (1.0 + reach * angle.sin()),
            )
        })
        .collect()
}

/// The outline of `kind` in its own box, or `None` if it encloses nothing.
/// Combined shapes are built elsewhere.
pub fn kind_path(kind: &ShapeKind, w: f32, h: f32) -> Option<Path> {
    let mut b = PathBuilder::new();
    match kind {
        ShapeKind::Rectangle { radius } => rounded_rect(&mut b, w, h, [*radius; 4]),
        ShapeKind::RoundedRect { radii } => rounded_rect(&mut b, w, h, *radii),
        ShapeKind::Ellipse => oval(&mut b, Rect::from_xywh(0.0, 0.0, w, h)?),
        ShapeKind::Line | ShapeKind::Arrow { .. } => {
            b.move_to(0.0, 0.0);
            b.line_to(w, h);
        }
        ShapeKind::Polygon { sides, radius } => {
            let points = polygon_points(*sides, w, h);
            fillet(&mut b, &points, &vec![*radius; points.len()]);
        }
        ShapeKind::Triangle { radius } => {
            let points = [(w / 2.0, 0.0), (w, h), (0.0, h)];
            fillet(&mut b, &points, &[*radius; 3]);
        }
        ShapeKind::Star {
            points,
            ratio,
            radius,
            smooth,
        } => {
            let pts = star_points(*points, *ratio, w, h);
            // Indents get a gentle curve of their own when asked for.
            let soft = if *smooth {
                (w.min(h) * 0.1).max(*radius)
            } else {
                0.0
            };
            let radii: Vec<f32> = (0..pts.len())
                .map(|i| if i % 2 == 0 { *radius } else { soft })
                .collect();
            fillet(&mut b, &pts, &radii);
        }
        ShapeKind::Path { commands, .. } => commands_into(&mut b, commands, 1.0, 1.0),
        ShapeKind::Custom { commands } => commands_into(&mut b, commands, w, h),
        ShapeKind::Combined { .. } => return None,
    }
    b.finish()
}

/// Draws `commands`, scaled by (sx, sy), into `b`.
pub fn commands_into(b: &mut PathBuilder, commands: &[PathCmd], sx: f32, sy: f32) {
    let at = |p: [f32; 2]| (p[0] * sx, p[1] * sy);
    let mut from = [f32::NAN; 2];
    for command in commands {
        let start = from;
        if let PathCmd::Move(p) | PathCmd::Line(p) | PathCmd::Cubic(_, _, p) = *command {
            from = p;
        }
        match *command {
            // The first point of a shape that is still being drawn.
            PathCmd::Cubic(_, c, d) if d == start && c == d => {}
            PathCmd::Move(p) => b.move_to(at(p).0, at(p).1),
            PathCmd::Line(p) => b.line_to(at(p).0, at(p).1),
            PathCmd::Cubic(a, c, d) => {
                b.cubic_to(at(a).0, at(a).1, at(c).0, at(c).1, at(d).0, at(d).1);
            }
            PathCmd::Close => b.close(),
        }
    }
}
