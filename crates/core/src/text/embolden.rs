//! Faux Bold and Faux Italic: thickening and slanting glyph outlines for
//! fonts that have no such face.

use kurbo::{Affine, BezPath, PathEl, Point, Shape, Vec2};

/// How far each edge moves out, as a fraction of the size.
const STRENGTH: f64 = 1.0 / 52.0;
/// The slant of a faux italic: 12 degrees.
const SLANT: f64 = 0.212_56;

/// How much wider a thickened letter is, as a fraction of the size.
/// Photoshop's drawn bold is wider by just what it adds to the strokes.
pub const WIDER: f32 = 2.0 * STRENGTH as f32;

pub fn slant(path: &mut BezPath) {
    // y points down here, so the top leans right with a negative factor.
    path.apply_affine(Affine::new([1.0, 0.0, -SLANT, 1.0, 0.0, 0.0]));
}

/// The points of one closed contour, curve handles included.
struct Contour {
    points: Vec<Point>,
    /// The elements after the first point: how many points each one takes.
    kinds: Vec<u8>,
}

fn contours(path: &BezPath) -> Vec<Contour> {
    let mut out: Vec<Contour> = Vec::new();
    for el in path.elements() {
        if let PathEl::MoveTo(p) = *el {
            out.push(Contour {
                points: vec![p],
                kinds: Vec::new(),
            });
            continue;
        }
        let Some(c) = out.last_mut() else { continue };
        match *el {
            PathEl::LineTo(p) => {
                c.points.push(p);
                c.kinds.push(1);
            }
            PathEl::QuadTo(a, p) => {
                c.points.extend([a, p]);
                c.kinds.push(2);
            }
            PathEl::CurveTo(a, b, p) => {
                c.points.extend([a, b, p]);
                c.kinds.push(3);
            }
            PathEl::MoveTo(_) | PathEl::ClosePath => {}
        }
    }
    out
}

fn direction(from: Point, to: Point) -> Option<Vec2> {
    let d = to - from;
    (d.hypot() > 1e-6).then(|| d.normalize())
}

/// Each point pushed along the bisector of its two edges.
fn pushed(points: &[Point], by: f64) -> Vec<Point> {
    let n = points.len();
    let step = |i: usize, forward: bool| {
        // Points on top of each other share the next real edge.
        (1..n).find_map(|k| {
            if forward {
                direction(points[i], points[(i + k) % n])
            } else {
                direction(points[(i + n - k % n) % n], points[i])
            }
        })
    };
    (0..n)
        .map(|i| {
            let (Some(a), Some(b)) = (step(i, false), step(i, true)) else {
                return points[i];
            };
            let normal = |v: Vec2| Vec2::new(-v.y, v.x);
            let sum = normal(a) + normal(b);
            let len = sum.hypot();
            if len < 1e-3 {
                return points[i];
            }
            // Keeps the edges parallel, but not into endless spikes.
            let reach = (2.0 / len).min(2.0);
            points[i] + sum / len * by * reach
        })
        .collect()
}

/// Moves every edge of a glyph outwards. `size` is the em size of `path`.
pub fn embolden(path: &BezPath, size: f64) -> BezPath {
    let by = size * STRENGTH;
    // Outer contours run one way in every font; which way is the font's own.
    let by = if path.area() > 0.0 { -by } else { by };
    let mut out = BezPath::new();
    for mut c in contours(path) {
        let closed = c.points.len() > 1 && c.points[0] == c.points[c.points.len() - 1];
        if closed {
            c.points.pop();
        }
        if c.points.len() < 3 {
            continue;
        }
        let mut moved = pushed(&c.points, by);
        moved.push(moved[0]);
        out.move_to(moved[0]);
        let mut at = 1;
        for k in c.kinds {
            let get = |i: usize| moved.get(at + i).copied().unwrap_or(moved[0]);
            match k {
                1 => out.line_to(get(0)),
                2 => out.quad_to(get(0), get(1)),
                _ => out.curve_to(get(0), get(1), get(2)),
            }
            at += usize::from(k);
        }
        out.close_path();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Rect;

    fn ring(outer: Rect, inner: Rect) -> BezPath {
        let mut p = outer.to_path(0.1);
        p.extend(inner.to_path(0.1).reverse_subpaths().elements().to_vec());
        p
    }

    #[test]
    fn a_square_ring_grows_out_and_its_hole_shrinks() {
        let path = ring(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            Rect::new(30.0, 30.0, 70.0, 70.0),
        );
        for p in [path.clone(), path.reverse_subpaths()] {
            let bold = embolden(&p, 104.0);
            let b = bold.bounding_box();
            assert!((b.x0 + 2.0).abs() < 1e-6, "{b:?}");
            assert!((b.y1 - 102.0).abs() < 1e-6, "{b:?}");
            let grown = bold.area().abs() - p.area().abs();
            let expected = (104.0f64.powi(2) - 36.0f64.powi(2)) - (100.0f64.powi(2) - 1600.0);
            assert!((grown - expected).abs() < 1e-6, "{grown} {expected}");
        }
    }

    #[test]
    fn slanting_leans_the_top_to_the_right() {
        let mut p = Rect::new(0.0, -100.0, 10.0, 0.0).to_path(0.1);
        slant(&mut p);
        let b = p.bounding_box();
        assert!(b.x1 > 30.0 && b.x0.abs() < 1e-6, "{b:?}");
    }
}
