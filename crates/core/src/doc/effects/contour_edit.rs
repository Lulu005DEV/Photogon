//! Changing the points of a contour.

use super::contour::Contour;

impl Contour {
    pub fn set_smooth(&mut self, i: usize, on: bool) {
        self.smooth.resize(self.points.len(), false);
        if let Some(v) = self.smooth.get_mut(i) {
            *v = on;
        }
        if !self.smooth.contains(&true) {
            self.smooth.clear();
        }
    }

    /// Adds a point on the line at `x`, smooth as the ones beside it are;
    /// returns its index.
    pub fn insert(&mut self, x: f32) -> usize {
        let y = self.ready().eval(x);
        let at = self.points.partition_point(|p| p.0 <= x);
        let round = at > 0 && self.is_smooth(at - 1) || self.is_smooth(at);
        self.smooth.resize(self.points.len(), false);
        self.points.insert(at, (x, y));
        self.smooth.insert(at, false);
        self.set_smooth(at, round);
        at
    }

    /// Takes a point away, but never the first or the last.
    pub fn remove(&mut self, i: usize) -> bool {
        let can = i > 0 && i + 1 < self.points.len();
        if can {
            self.points.remove(i);
            if i < self.smooth.len() {
                self.smooth.remove(i);
            }
        }
        can
    }

    /// Moves a point, not past its neighbours. The two ends only go up and
    /// down.
    pub fn move_to(&mut self, i: usize, (x, y): (f32, f32)) {
        let last = self.points.len().saturating_sub(1);
        let x = match i {
            0 => 0.0,
            _ if i >= last => 1.0,
            _ => x.clamp(self.points[i - 1].0, self.points[i + 1].0),
        };
        if let Some(p) = self.points.get_mut(i) {
            *p = (x, y.clamp(0.0, 1.0));
        }
    }
}
