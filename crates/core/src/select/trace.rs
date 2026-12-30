//! Make Work Path: the outline of a selection as curves.

use std::collections::HashMap;

use super::outline::outline;
use crate::doc::{Anchor, PenPath, Point, SubPath, fit_stroke};
use crate::tile::Plane;

type Corner = (i32, i32);

/// Runs at least this long on both sides make a real corner, not a step of
/// a slanted or curved edge.
const RUN: i32 = 4;

/// The outline as closed loops of corners.
fn loops(selection: &Plane<u8>) -> Vec<Vec<Corner>> {
    let mut next: HashMap<Corner, Vec<Corner>> = HashMap::new();
    let segments = outline(selection);
    // Long runs are cut where another run ends on them.
    let mut ends: HashMap<Corner, u8> = HashMap::new();
    for s in &segments {
        for e in s {
            *ends.entry(*e).or_default() += 1;
        }
    }
    let mut join = |a: Corner, b: Corner| {
        next.entry(a).or_default().push(b);
        next.entry(b).or_default().push(a);
    };
    for &[a, b] in &segments {
        let (dx, dy) = ((b.0 - a.0).signum(), (b.1 - a.1).signum());
        let mut from = a;
        let mut at = a;
        while at != b {
            at = (at.0 + dx, at.1 + dy);
            if at == b || ends.contains_key(&at) {
                join(from, at);
                from = at;
            }
        }
    }
    let mut out = Vec::new();
    while let Some(&start) = next.iter().find(|(_, v)| !v.is_empty()).map(|(k, _)| k) {
        let mut path = vec![start];
        let mut at = start;
        let mut from: Option<Corner> = None;
        while let Some(choices) = next.get_mut(&at) {
            // Where two loops touch, turn rather than run straight on.
            let straight = from.map(|f| (at.0 - f.0, at.1 - f.1));
            let turn = |c: &Corner| {
                let d = (c.0 - at.0, c.1 - at.1);
                straight.is_none_or(|s| s.0 * d.0 + s.1 * d.1 == 0)
            };
            let pick = choices.iter().position(turn).unwrap_or(0);
            if choices.is_empty() {
                break;
            }
            let to = choices.swap_remove(pick);
            if let Some(back) = next.get_mut(&to)
                && let Some(i) = back.iter().position(|&c| c == at)
            {
                back.swap_remove(i);
            }
            from = Some(at);
            at = to;
            if at == start {
                break;
            }
            path.push(at);
        }
        if path.len() > 3 {
            out.push(straightened(path));
        }
    }
    out
}

/// Leaves out points in the middle of a straight run.
fn straightened(path: Vec<Corner>) -> Vec<Corner> {
    let n = path.len();
    (0..n)
        .filter(|&i| {
            let (a, b, c) = (path[(i + n - 1) % n], path[i], path[(i + 1) % n]);
            (b.0 - a.0) * (c.1 - b.1) != (b.1 - a.1) * (c.0 - b.0)
        })
        .map(|i| path[i])
        .collect()
}

fn length(a: Corner, b: Corner) -> i32 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs()
}

/// The points a curve is fitted through: the middles of short steps, and
/// both ends of long runs. The loop starts at a real corner if it has one.
fn samples(path: &[Corner]) -> Vec<(Point, bool)> {
    let n = path.len();
    let real = |i: usize| {
        let (a, b, c) = (path[(i + n - 1) % n], path[i % n], path[(i + 1) % n]);
        length(a, b) >= RUN && length(b, c) >= RUN
    };
    let first = (0..n).find(|&i| real(i)).unwrap_or(0);
    let f = |c: Corner| [c.0 as f32, c.1 as f32];
    let mut out = Vec::new();
    for k in 0..n {
        let i = (first + k) % n;
        let (a, b) = (path[i], path[(i + 1) % n]);
        if real(i) {
            out.push((f(a), true));
        }
        let (p, q) = (f(a), f(b));
        let steps = (length(a, b) / 6).max(1);
        for s in 0..steps {
            let t = (s as f32 + 0.5) / steps as f32;
            out.push(([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t], false));
        }
    }
    out
}

fn is_straight(run: &[Point]) -> bool {
    let (Some(a), Some(b)) = (run.first(), run.last()) else {
        return true;
    };
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let long = dx.hypot(dy);
    if long < 1.0 {
        return false;
    }
    run.iter()
        .all(|p| ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / long < 0.75)
}

/// One closed subpath through the samples.
fn fitted(samples: &[(Point, bool)], tolerance: f64) -> SubPath {
    let mut points: Vec<Point> = samples.iter().map(|s| s.0).collect();
    points.push(points[0]);
    let mut cuts: Vec<usize> = (0..samples.len()).filter(|&i| samples[i].1).collect();
    if cuts.first() != Some(&0) {
        cuts.insert(0, 0);
    }
    cuts.push(points.len() - 1);
    let mut anchors: Vec<Anchor> = Vec::new();
    for w in cuts.windows(2) {
        let run = &points[w[0]..=w[1]];
        let part = if is_straight(run) {
            vec![Anchor::corner(run[0]), Anchor::corner(run[run.len() - 1])]
        } else {
            fit_stroke(run, tolerance)
        };
        let mut part = part.into_iter();
        if let (Some(last), Some(first)) = (anchors.last_mut(), part.next()) {
            last.after = first.after;
        } else {
            anchors.push(Anchor::corner(run[0]));
            if let Some(first) = fit_first(run, tolerance) {
                anchors[0].after = first;
            }
        }
        anchors.extend(part);
    }
    // The last point lies on the first: join them.
    if anchors.len() > 2
        && let Some(end) = anchors.pop()
    {
        anchors[0].before = end.before;
    }
    SubPath {
        anchors,
        closed: true,
        op: None,
    }
}

/// The handle that leaves the first point of a run.
fn fit_first(run: &[Point], tolerance: f64) -> Option<Point> {
    if is_straight(run) {
        return None;
    }
    fit_stroke(run, tolerance).first().map(|a| a.after)
}

/// The outline of the half-selected edge as a path. `tolerance` is how far,
/// in pixels, the curves may stray from it (0.5 to 10).
pub fn to_path(selection: &Plane<u8>, name: &str, tolerance: f64) -> PenPath {
    PenPath {
        name: name.to_owned(),
        subpaths: loops(selection)
            .iter()
            .filter(|l| l.len() > 3)
            .map(|l| fitted(&samples(l), tolerance.clamp(0.5, 10.0)))
            .collect(),
        ..PenPath::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::IRect;

    #[test]
    fn a_box_becomes_four_corners() {
        let mut s: Plane<u8> = Plane::new(0);
        s.update_rect(IRect::new(20, 30, 300, 200), |_, _, _| 255);
        let p = to_path(&s, "Work Path", 2.0);
        assert_eq!(p.subpaths.len(), 1);
        let mut at: Vec<_> = p.subpaths[0].anchors.iter().map(|a| a.point).collect();
        at.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        assert_eq!(
            at,
            [[20.0, 30.0], [20.0, 230.0], [320.0, 30.0], [320.0, 230.0]]
        );
    }

    #[test]
    fn a_disc_becomes_a_few_smooth_curves() {
        let mut s: Plane<u8> = Plane::new(0);
        let area = IRect::new(0, 0, 600, 400);
        s.update_rect(area, |x, y, _| {
            let d = (x as f32 + 0.5 - 300.0).hypot(y as f32 + 0.5 - 200.0);
            u8::from(d < 150.0) * 255
        });
        let p = to_path(&s, "Work Path", 1.0);
        let anchors = &p.subpaths[0].anchors;
        assert!((4..=16).contains(&anchors.len()), "{}", anchors.len());
        for a in anchors {
            let r = (a.point[0] - 300.0).hypot(a.point[1] - 200.0);
            assert!((r - 150.0).abs() < 1.5, "{r}");
        }
    }

    #[test]
    fn a_ring_has_two_subpaths() {
        let mut s: Plane<u8> = Plane::new(0);
        s.update_rect(IRect::new(0, 0, 100, 100), |_, _, _| 255);
        s.update_rect(IRect::new(30, 30, 40, 40), |_, _, _| 0);
        assert_eq!(to_path(&s, "", 1.0).subpaths.len(), 2);
    }
}
