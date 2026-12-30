//! The line of a stroke: where the pointer is, and where the brush has come
//! to behind it.

use super::BrushSettings;
use super::pen::Pen;
use super::smooth::Smooth;

/// The string at full smoothing, in pixels of the screen.
const STRING: f32 = 100.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Trail {
    /// Where the brush is.
    pub last: (f32, f32),
    /// Where the pointer really is.
    pub raw: (f32, f32),
    /// The pen at the end of the line.
    pub pen: Pen,
    /// The way the line goes, once it has moved.
    pub heading: Option<f32>,
    amount: f32,
    how: Smooth,
    zoom: f32,
}

impl Trail {
    pub fn new(brush: &BrushSettings, zoom: f32, pen: Pen, at: (f32, f32)) -> Self {
        Self {
            last: at,
            raw: at,
            pen,
            heading: None,
            amount: brush.smoothing.clamp(0.0, 1.0),
            how: brush.smooth,
            zoom,
        }
    }

    /// How much of the way is left out at each move, 0 to 0.95.
    fn lag(&self) -> f32 {
        let closer = if self.how.zoom {
            self.zoom.clamp(0.1, 10.0).sqrt()
        } else {
            1.0
        };
        (self.amount / closer.max(1.0)).min(0.95)
    }

    /// The length of the string in pixels of the picture, when there is one.
    pub fn string(&self) -> Option<f32> {
        let zoom = if self.how.zoom {
            self.zoom.max(0.01)
        } else {
            1.0
        };
        (self.how.pulled && self.amount > 0.0).then(|| STRING * self.amount / zoom)
    }

    fn part(&self, share: f32) -> (f32, f32) {
        (
            self.last.0 + (self.raw.0 - self.last.0) * share,
            self.last.1 + (self.raw.1 - self.last.1) * share,
        )
    }

    fn behind(&self) -> f32 {
        (self.raw.0 - self.last.0).hypot(self.raw.1 - self.last.1)
    }

    /// Where the brush goes for a pointer that has come to `to`.
    pub fn follow(&mut self, to: (f32, f32)) -> (f32, f32) {
        self.raw = to;
        let share = match self.string() {
            Some(long) => 1.0 - (long / self.behind().max(1e-6)).min(1.0),
            None => 1.0 - self.lag(),
        };
        self.part(share)
    }

    /// Where the brush goes in `seconds` of the pointer resting.
    pub fn rest(&self, seconds: f32) -> Option<(f32, f32)> {
        let waits = self.how.pulled || !self.how.catch_up || self.amount <= 0.0;
        if waits || self.behind() < 0.5 {
            return None;
        }
        // As far as sixty moves a second would take it.
        let left = self.lag().powf((seconds * 60.0).clamp(0.2, 30.0));
        Some(self.part(1.0 - left))
    }

    /// Where the brush goes when the button is let go.
    pub fn ending(&self) -> Option<(f32, f32)> {
        (self.amount <= 0.0 || self.how.at_end).then_some(self.raw)
    }
}
