//! Running text along a path.

use kurbo::{Affine, BezPath, Point, Vec2, flatten};

use super::layout::Glyph;
use crate::doc::TextPath;
use crate::vector::bez_of;

/// A path cut into short straight pieces with the length up to each point.
pub struct Measure {
    points: Vec<Point>,
    length: Vec<f64>,
    /// Past the end it starts over, as a closed path can.
    pub goes_round: bool,
}

impl Measure {
    pub fn new(path: &TextPath) -> Option<Self> {
        let mut bez: BezPath = bez_of(&path.commands);
        if path.flip {
            bez = bez.reverse_subpaths();
        }
        let mut points: Vec<Point> = Vec::new();
        flatten(bez.elements().iter().copied(), 0.1, |el| match el {
            kurbo::PathEl::MoveTo(p) if points.is_empty() => points.push(p),
            kurbo::PathEl::LineTo(p) if !points.is_empty() => points.push(p),
            // Only the first piece is followed.
            _ => {}
        });
        let mut at = 0.0;
        let mut length = vec![0.0];
        for w in points.windows(2) {
            at += w[0].distance(w[1]);
            length.push(at);
        }
        (points.len() > 1 && at > 0.0).then_some(Self {
            points,
            length,
            goes_round: false,
        })
    }

    pub fn total(&self) -> f64 {
        self.length.last().copied().unwrap_or(0.0)
    }

    /// It ends where it began.
    pub fn closed(&self) -> bool {
        let last = self.points[self.points.len() - 1];
        self.points[0].distance(last) < 1e-3 * self.total()
    }

    /// The point `s` along the path, and the way it goes there.
    pub fn stand(&self, s: f64) -> (Point, Vec2) {
        let step = (self.total() / 400.0).clamp(0.05, 1.0);
        let way = self.at(s + step) - self.at(s - step);
        let way = if way.hypot() > 0.0 {
            way.normalize()
        } else {
            Vec2::new(1.0, 0.0)
        };
        (self.at(s), way)
    }

    /// How far along the path the place nearest to `p` is.
    pub fn nearest(&self, p: Point) -> f64 {
        let mut best = (f64::MAX, 0.0);
        for (w, l) in self.points.windows(2).zip(self.length.windows(2)) {
            let line = w[1] - w[0];
            let t = (p - w[0]).dot(line) / line.hypot2().max(1e-12);
            let t = t.clamp(0.0, 1.0);
            let away = p.distance(w[0].lerp(w[1], t));
            if away < best.0 {
                best = (away, l[0] + (l[1] - l[0]) * t);
            }
        }
        best.1
    }

    /// The point `s` along the path, held to its ends.
    pub fn at(&self, s: f64) -> Point {
        let s = if self.goes_round {
            s.rem_euclid(self.total())
        } else {
            s.clamp(0.0, self.total())
        };
        let i = self
            .length
            .partition_point(|&l| l < s)
            .clamp(1, self.points.len() - 1);
        let span = self.length[i] - self.length[i - 1];
        let t = if span > 0.0 {
            (s - self.length[i - 1]) / span
        } else {
            0.0
        };
        self.points[i - 1].lerp(self.points[i], t)
    }

    /// Where a glyph goes: its baseline follows the chord of the path under
    /// it, `drop` below. `None` once the glyph's middle is off either end.
    pub fn place(&self, start: f64, glyph: &Glyph, drop: f64) -> Option<Affine> {
        let advance = f64::from(glyph.advance);
        let mid = start + f64::from(glyph.x) + advance / 2.0;
        if !self.goes_round && (mid < 0.0 || mid > self.total()) {
            return None;
        }
        let (a, b) = (self.at(mid - advance / 2.0), self.at(mid + advance / 2.0));
        let angle = (b.y - a.y).atan2(b.x - a.x);
        let centre = a.midpoint(b);
        Some(
            Affine::translate(centre.to_vec2())
                * Affine::rotate(angle)
                * Affine::translate((-advance / 2.0, f64::from(glyph.y) + drop)),
        )
    }
}
