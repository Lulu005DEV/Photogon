//! Editing pen paths: smooth points, adding a point inside a segment,
//! finding the nearest part of a path, transforming, and fitting curves to
//! freehand strokes.

use kurbo::{
    Affine, BezPath, CubicBez, ParamCurve, ParamCurveNearest, Point as KPoint, Rect, Shape,
};

use super::path::{Anchor, PenPath, Point, SubPath};

fn kp(p: Point) -> KPoint {
    KPoint::new(f64::from(p[0]), f64::from(p[1]))
}

fn xy(p: KPoint) -> Point {
    [p.x as f32, p.y as f32]
}

impl Anchor {
    /// A smooth point that flows from `prev` through `point` to `next`: its
    /// handles lie along the line between its neighbours (a Catmull-Rom
    /// spline). With one neighbour missing the end is a straight run.
    pub fn flowing(prev: Option<Point>, point: Point, next: Option<Point>) -> Self {
        let (Some(before), Some(after)) = (
            prev.or(next.map(|n| mirror(n, point))),
            next.or(prev.map(|p| mirror(p, point))),
        ) else {
            return Self::corner(point);
        };
        let dir = [(after[0] - before[0]) / 6.0, (after[1] - before[1]) / 6.0];
        Self {
            point,
            before: [point[0] - dir[0], point[1] - dir[1]],
            after: [point[0] + dir[0], point[1] + dir[1]],
        }
    }

    pub fn is_corner(&self) -> bool {
        self.before == self.point && self.after == self.point
    }
}

fn mirror(p: Point, about: Point) -> Point {
    [2.0 * about[0] - p[0], 2.0 * about[1] - p[1]]
}

impl SubPath {
    /// How many segments join the points, the closing one included.
    pub fn segments(&self) -> usize {
        match self.anchors.len() {
            0 | 1 => 0,
            n if self.closed => n,
            n => n - 1,
        }
    }

    /// The two anchors a segment joins, by index.
    pub fn ends(&self, segment: usize) -> Option<(usize, usize)> {
        let n = self.anchors.len();
        (segment < self.segments()).then_some((segment, (segment + 1) % n))
    }

    fn curve(&self, segment: usize) -> Option<CubicBez> {
        let (a, b) = self.ends(segment)?;
        let (a, b) = (self.anchors.get(a)?, self.anchors.get(b)?);
        Some(CubicBez::new(
            kp(a.point),
            kp(a.after),
            kp(b.before),
            kp(b.point),
        ))
    }

    /// Adds a point on `segment`, `t` of the way along, without changing the
    /// shape of the path. Returns the new point's index.
    pub fn split(&mut self, segment: usize, t: f64) -> Option<usize> {
        let curve = self.curve(segment)?;
        let (a, b) = self.ends(segment)?;
        let t = t.clamp(0.001, 0.999);
        let (left, right) = (curve.subsegment(0.0..t), curve.subsegment(t..1.0));
        let straight = self.anchors[a].after == self.anchors[a].point
            && self.anchors[b].before == self.anchors[b].point;
        let new = if straight {
            Anchor::corner(xy(left.p3))
        } else {
            Anchor {
                point: xy(left.p3),
                before: xy(left.p2),
                after: xy(right.p1),
            }
        };
        if !straight {
            self.anchors[a].after = xy(left.p1);
            self.anchors[b].before = xy(right.p2);
        }
        // The closing segment's new point goes at the end of the list.
        let at = if b == 0 { self.anchors.len() } else { b };
        self.anchors.insert(at, new);
        Some(at)
    }

    /// Re-flows the handles of the points `auto` picks, so that a run of
    /// clicks turns into a smooth curve.
    pub fn flow(&mut self, auto: impl Fn(usize) -> bool) {
        let n = self.anchors.len();
        let around = |i: usize, step: isize| -> Option<Point> {
            let j = i as isize + step;
            if (0..n as isize).contains(&j) {
                Some(self.anchors[j as usize].point)
            } else if self.closed && n > 2 {
                Some(self.anchors[j.rem_euclid(n as isize) as usize].point)
            } else {
                None
            }
        };
        let fresh: Vec<Anchor> = (0..n)
            .map(|i| {
                if auto(i) {
                    Anchor::flowing(around(i, -1), self.anchors[i].point, around(i, 1))
                } else {
                    self.anchors[i]
                }
            })
            .collect();
        self.anchors = fresh;
    }
}

/// The nearest place on a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    pub sub: usize,
    pub segment: usize,
    pub t: f64,
    pub distance: f64,
}

impl PenPath {
    /// The closest point of any segment to `p`, if within `reach`.
    pub fn nearest(&self, p: Point, reach: f32) -> Option<Near> {
        let target = kp(p);
        let mut best: Option<Near> = None;
        for (sub, s) in self.subpaths.iter().enumerate() {
            for segment in 0..s.segments() {
                let Some(curve) = s.curve(segment) else {
                    continue;
                };
                let hit = curve.nearest(target, 1e-3);
                let distance = hit.distance_sq.sqrt();
                if distance <= f64::from(reach) && best.is_none_or(|b| distance < b.distance) {
                    best = Some(Near {
                        sub,
                        segment,
                        t: hit.t,
                        distance,
                    });
                }
            }
        }
        best
    }

    /// The box around the points and handles of `sub`, or of everything.
    pub fn bounds(&self, sub: Option<usize>) -> Option<Rect> {
        let mut path = BezPath::new();
        let all = self.subpaths.iter().enumerate();
        for (_, s) in all.filter(|(i, _)| sub.is_none_or(|k| k == *i)) {
            for a in &s.anchors {
                path.move_to(kp(a.point));
                path.line_to(kp(a.after));
                path.line_to(kp(a.before));
            }
        }
        (!path.elements().is_empty()).then(|| path.bounding_box())
    }

    /// The box around the points only.
    pub fn point_bounds(&self) -> Option<Rect> {
        self.subpaths
            .iter()
            .flat_map(|s| s.anchors.iter().map(|a| kp(a.point)))
            .map(|p| Rect::from_points(p, p))
            .reduce(|a, b| a.union(b))
    }

    /// Every point and handle moved through `m`.
    pub fn transform(&mut self, m: Affine) {
        self.map(|p| xy(m * kp(p)));
    }
}
