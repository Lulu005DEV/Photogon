//! Fitting smooth curves to a freehand stroke (Schneider's algorithm, "An
//! Algorithm for Automatically Fitting Digitized Curves", Graphics Gems).

use kurbo::Vec2;

use super::fit_math::{Cubic, chord_parameters, generate, reparameterise, worst};
use super::path::{Anchor, Point};

/// How sharply a stroke must turn to be left as a corner, in radians.
const CORNER: f64 = 0.95;

/// The most one curve may turn before it is cut in two, in radians.
const MAX_BEND: f64 = 1.9;

fn v(p: Point) -> Vec2 {
    Vec2::new(f64::from(p[0]), f64::from(p[1]))
}

fn unit(a: Vec2) -> Vec2 {
    let n = a.hypot();
    if n < 1e-9 { Vec2::ZERO } else { a / n }
}

fn fit(pts: &[Vec2], t1: Vec2, t2: Vec2, tolerance: f64, out: &mut Vec<Cubic>) {
    let n = pts.len();
    if n == 2 {
        let third = (pts[1] - pts[0]).hypot() / 3.0;
        out.push([pts[0], pts[0] + t1 * third, pts[1] + t2 * third, pts[1]]);
        return;
    }
    let limit = tolerance * tolerance;
    let mut u = chord_parameters(pts);
    let mut curve = generate(pts, &u, t1, t2);
    let (mut error, mut split) = worst(&curve, pts, &u);
    // A curve that turns much past a right angle is cut in two, so that the
    // anchors it leaves are easy to edit.
    let bent = t1.dot(-t2).clamp(-1.0, 1.0).acos() > MAX_BEND;
    if error < limit && !bent {
        out.push(curve);
        return;
    }
    // Close enough to be worth improving the parameters before splitting.
    if error < limit * 16.0 && !bent {
        for _ in 0..6 {
            u = reparameterise(&curve, pts, &u);
            curve = generate(pts, &u, t1, t2);
            (error, split) = worst(&curve, pts, &u);
            if error < limit {
                out.push(curve);
                return;
            }
        }
    }
    let split = if bent && error < limit { n / 2 } else { split }.clamp(1, n - 2);
    let mut middle = unit(pts[split - 1] - pts[split + 1]);
    if middle == Vec2::ZERO {
        middle = unit(pts[split] - pts[split + 1]);
    }
    fit(&pts[..=split], t1, middle, tolerance, out);
    fit(&pts[split..], -middle, t2, tolerance, out);
}

/// The direction of the stroke at one end, from a point far enough along
/// that jitter does not decide it.
fn end_tangent(pts: &[Vec2], from_start: bool, reach: f64) -> Vec2 {
    let n = pts.len();
    let (own, others): (Vec2, Vec<Vec2>) = if from_start {
        (pts[0], pts[1..].to_vec())
    } else {
        (pts[n - 1], pts[..n - 1].iter().rev().copied().collect())
    };
    let far = others
        .iter()
        .find(|&&p| (p - own).hypot() >= reach)
        .or(others.last())
        .copied()
        .unwrap_or(own);
    unit(far - own)
}

/// Indices where the stroke turns by more than `CORNER` within `reach`.
fn corners(pts: &[Vec2], reach: f64) -> Vec<usize> {
    let n = pts.len();
    let along = |i: usize, back: bool| -> Option<Vec2> {
        let mut j = i;
        loop {
            j = if back { j.checked_sub(1)? } else { j + 1 };
            if j >= n {
                return None;
            }
            if (pts[j] - pts[i]).hypot() >= reach {
                return Some(pts[j]);
            }
        }
    };
    let turn: Vec<f64> = (0..n)
        .map(|i| match (along(i, true), along(i, false)) {
            (Some(a), Some(c)) => {
                let (u, w) = (pts[i] - a, c - pts[i]);
                u.cross(w).atan2(u.dot(w)).abs()
            }
            _ => 0.0,
        })
        .collect();
    let mut found = Vec::new();
    for i in 1..n.saturating_sub(1) {
        let peak = turn[i] > CORNER && turn[i] >= turn[i - 1] && turn[i] > turn[i + 1];
        if peak && found.last().is_none_or(|&last| i - last > 2) {
            found.push(i);
        }
    }
    found
}

/// Curves through a freehand stroke: the points are joined into anchors
/// that stay within `tolerance` pixels of the line that was drawn. Sharp
/// turns stay corners.
pub fn fit_stroke(points: &[Point], tolerance: f64) -> Vec<Anchor> {
    let mut pts: Vec<Vec2> = Vec::new();
    for &p in points {
        if pts.last().is_none_or(|&l| (l - v(p)).hypot() > 1e-6) {
            pts.push(v(p));
        }
    }
    let tolerance = tolerance.max(1e-3);
    if pts.len() < 2 {
        return points
            .first()
            .map(|&p| Anchor::corner(p))
            .into_iter()
            .collect();
    }
    let reach = (tolerance * 3.0).max(8.0);
    let mut cuts = vec![0];
    cuts.extend(corners(&pts, reach));
    cuts.push(pts.len() - 1);
    let mut curves = Vec::new();
    for pair in cuts.windows(2) {
        let run = &pts[pair[0]..=pair[1]];
        if run.len() < 2 {
            continue;
        }
        let t1 = end_tangent(run, true, tolerance * 2.0);
        let t2 = end_tangent(run, false, tolerance * 2.0);
        fit(run, t1, t2, tolerance, &mut curves);
    }
    let xy = |p: Vec2| [p.x as f32, p.y as f32];
    let mut out: Vec<Anchor> = Vec::new();
    for c in curves {
        match out.last_mut() {
            Some(last) if (v(last.point) - c[0]).hypot() < 1e-3 => last.after = xy(c[1]),
            _ => {
                let mut a = Anchor::corner(xy(c[0]));
                a.after = xy(c[1]);
                out.push(a);
            }
        }
        let mut end = Anchor::corner(xy(c[3]));
        end.before = xy(c[2]);
        out.push(end);
    }
    out
}
