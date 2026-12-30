//! The animated zoom.

use egui::Pos2;

use super::view::View;

/// An animated zoom: from one zoom and centre to another.
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    from: (f32, Pos2),
    to: (f32, Pos2),
    started: f64,
}

/// How long an animated zoom takes, in seconds.
const GLIDE: f64 = 0.14;

impl View {
    /// Makes a zoom change glide there from `now` on, or jump if `now` is
    /// `None`. A glide already under way is finished first.
    pub fn glide(&mut self, now: Option<f64>, change: impl FnOnce(&mut Self)) {
        if let Some(g) = self.glide.take() {
            (self.zoom, self.center) = g.to;
        }
        let from = (self.zoom, self.center);
        change(self);
        let to = (self.zoom, self.center);
        if let Some(started) = now.filter(|_| from.0 != to.0) {
            (self.zoom, self.center) = from;
            self.glide = Some(Glide { from, to, started });
        }
    }

    /// Moves a glide along. True while there is more to come.
    pub fn advance(&mut self, now: f64) -> bool {
        let Some(g) = self.glide else {
            return false;
        };
        let t = ((now - g.started) / GLIDE).clamp(0.0, 1.0) as f32;
        if t >= 1.0 {
            (self.zoom, self.center) = g.to;
            self.glide = None;
            return false;
        }
        let ease = t * t * (3.0 - 2.0 * t);
        self.zoom = g.from.0 * (g.to.0 / g.from.0).powf(ease);
        // This keeps the point the zoom is about still on screen.
        let inverse = |z: f32| 1.0 / z;
        let share =
            (inverse(self.zoom) - inverse(g.from.0)) / (inverse(g.to.0) - inverse(g.from.0));
        self.center = g.from.1 + (g.to.1 - g.from.1) * share;
        true
    }
}
