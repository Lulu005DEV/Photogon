//! Lifting what is selected in Vanishing Point, filling it and laying it down.

use super::{Kit, Work};
use photogon_core::vanish::{Float, Picture, lift};
use std::sync::Arc;

impl Work {
    /// Lays the floating picture down where it is.
    pub fn lay_down(&mut self) {
        let Some((i, float)) = self.marquee.float.take() else {
            return;
        };
        if let Some(sheet) = self.sheets.get(i).and_then(Option::as_ref) {
            float.lay(&mut self.pixels, sheet, self.canvas);
        }
    }

    /// Takes the area off the picture as something that floats.
    pub(super) fn float_area(&mut self) {
        let Some((i, area)) = self.marquee.area else {
            return;
        };
        let made = self.sheets[i]
            .as_ref()
            .and_then(|s| lift(self.source(), s, area));
        let Some(picture) = made else {
            return;
        };
        let center = ((area[0] + area[2]) / 2.0, (area[1] + area[3]) / 2.0);
        let mut float = Float::new(Arc::new(picture), center, area[2] - area[0]);
        float.size.1 = area[3] - area[1];
        self.dress(&mut float);
        self.marquee.float = Some((i, float));
        self.marquee.area = None;
    }

    /// Gives a float the settings of the panel.
    pub fn dress(&self, f: &mut Float) {
        f.feather = f64::from(self.marquee.feather);
        f.opacity = self.marquee.opacity / 100.0;
        f.heal = self.marquee.heal;
    }

    /// Fills the area with what is `by` away from it.
    pub(super) fn fill_area(&mut self, by: (f64, f64)) {
        let Some((i, [l, t, r, b])) = self.marquee.area else {
            return;
        };
        let Some(sheet) = self.sheets[i].as_ref() else {
            return;
        };
        let from = [l + by.0, t + by.1, r + by.0, b + by.1];
        let Some(picture) = lift(self.source(), sheet, from) else {
            return;
        };
        let center = ((l + r) / 2.0, (t + b) / 2.0);
        let mut float = Float::new(Arc::new(picture), center, r - l);
        float.size.1 = b - t;
        self.dress(&mut float);
        self.note_step();
        if let Some(sheet) = self.sheets[i].as_ref() {
            float.lay(&mut self.pixels, sheet, self.canvas);
        }
    }

    /// Lets a picture float over the chosen plane, or the last one.
    pub fn drop_in(&mut self, picture: Picture) {
        self.lay_down();
        let sound = |i: &usize| self.sheets.get(*i).is_some_and(Option::is_some);
        let chosen = self.chosen.map(|c| c.0).filter(sound);
        let Some(i) = chosen.or_else(|| (0..self.sheets.len()).rev().find(sound)) else {
            self.note = "Make a plane first; then the picture lies on it.";
            return;
        };
        let Some(sheet) = self.sheets[i].as_ref() else {
            return;
        };
        let plane = self.chosen.filter(|c| c.0 == i).map_or(0, |c| c.1);
        let [l, t, r, b] = sheet.panels[plane.min(sheet.panels.len() - 1)].area;
        // At its own size, or smaller to fit on the plane.
        let wide = (picture.w as f64).min((r - l) * 0.7);
        let wide = wide.min((b - t) * 0.7 * picture.w as f64 / picture.h.max(1) as f64);
        let center = ((l + r) / 2.0, (t + b) / 2.0);
        let mut float = Float::new(Arc::new(picture), center, wide.max(1.0));
        self.dress(&mut float);
        self.note_step();
        self.marquee.float = Some((i, float));
        self.kit = Kit::Transform;
        self.note = "";
    }
}
