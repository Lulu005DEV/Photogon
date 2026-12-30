//! Text along a path: where each glyph and each place of the straight
//! layout goes, and back.

use kurbo::{Affine, Point, Vec2};

use super::layout::{Glyph, Layout};
use super::path::Measure;
use crate::doc::TextSpec;

pub struct Along {
    measure: Measure,
    /// Where along the path the layout's x = 0 lies.
    start: f64,
    /// Where the text begins in the layout.
    left: f64,
    /// How far below the path the baseline runs.
    drop: f64,
}

impl Along {
    /// `None` when the text is not on a path.
    pub fn of(spec: &TextSpec, layout: &Layout) -> Option<Self> {
        let path = spec.on_path.as_ref()?;
        let mut measure = Measure::new(path)?;
        measure.goes_round = measure.closed();
        let left = layout.lines.iter().map(|l| l.x0).fold(f32::MAX, f32::min);
        let left = if left == f32::MAX { 0.0 } else { left };
        let left = f64::from(left);
        let (start, drop) = match path.dynamic {
            Some(d) => (
                f64::from(d.span[0]) * measure.total() - left,
                f64::from(d.side.drop() * spec.size),
            ),
            None => (f64::from(path.start), 0.0),
        };
        Some(Self {
            measure,
            start,
            left,
            drop,
        })
    }

    pub(super) fn place(&self, glyph: &Glyph) -> Option<Affine> {
        // Once round a closed path is as far as text goes.
        let middle = f64::from(glyph.x + glyph.advance / 2.0) - self.left;
        if self.measure.goes_round && middle > self.measure.total() {
            return None;
        }
        self.measure.place(self.start, glyph, self.drop)
    }

    /// Where a place of the straight layout is.
    pub fn at(&self, x: f32, y: f32) -> Point {
        let s = self.start + f64::from(x);
        let (p, along) = self.measure.stand(s);
        p + along.turn_90() * (f64::from(y) + self.drop)
    }

    /// The place of the straight layout that is nearest to `p`.
    pub fn back(&self, p: Point) -> (f32, f32) {
        let s = self.measure.nearest(p);
        let (q, along) = self.measure.stand(s);
        let y = (p - q).dot(along.turn_90()) - self.drop;
        let mut x = s - self.start;
        if self.measure.goes_round && x < self.left {
            x += self.measure.total();
        }
        (x as f32, y as f32)
    }
}

/// The line of a text on a path, for its handles.
pub struct TextLine(Measure);

impl TextLine {
    pub fn of(spec: &TextSpec) -> Option<Self> {
        Measure::new(spec.on_path.as_ref()?).map(Self)
    }

    pub fn total(&self) -> f32 {
        self.0.total() as f32
    }

    pub fn closed(&self) -> bool {
        self.0.closed()
    }

    /// The place at `part` of the line, and which way it goes there.
    pub fn at(&self, part: f32) -> (Point, Vec2) {
        let part = if self.closed() {
            part.rem_euclid(1.0)
        } else {
            part
        };
        self.0.stand(f64::from(part) * self.0.total())
    }

    /// The part of the line nearest to a point.
    pub fn nearest(&self, p: Point) -> f32 {
        (self.0.nearest(p) / self.0.total()) as f32
    }
}
