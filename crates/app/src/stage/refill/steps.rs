//! Steps back, keys and the sampling area of the Content-Aware Fill window.

use super::*;
use egui::{Key, Modifiers};
use photogon_core::paint::sampling_area;
use photogon_core::{IRect, Plane};

#[derive(Clone)]
pub(super) struct Moment {
    pub(super) hole: Plane<u8>,
    pub(super) sample: Plane<u8>,
    pub(super) area: Area,
}

pub(super) const STEPS: usize = 60;

impl Work {
    /// Paints the sampling area as Auto, Rectangular or Custom begins.
    pub fn reset_area(&mut self) {
        let hole = self.hole.content_bounds();
        self.sample = Plane::new(0);
        let rect = match self.area {
            Area::Auto => sampling_area(hole, self.canvas),
            Area::Rectangular => {
                let by = (hole.w.max(hole.h) / 2).max(24);
                hole.inflate(by).intersect(self.canvas)
            }
            Area::Custom => IRect::new(0, 0, 0, 0),
        };
        if !rect.is_empty() {
            let all = vec![255; rect.area() as usize];
            self.sample.write_rect(rect, &all);
        }
        self.touch();
    }

    pub(super) fn touch(&mut self) {
        (self.stale, self.redraw) = (true, true);
    }

    pub(super) fn moment(&self) -> Moment {
        Moment {
            hole: self.hole.clone(),
            sample: self.sample.clone(),
            area: self.area,
        }
    }

    pub fn note_step(&mut self) {
        self.ahead.clear();
        self.past.push(self.moment());
        if self.past.len() > STEPS {
            self.past.remove(0);
        }
    }

    pub(super) fn step(&mut self, back: bool) {
        let now = self.moment();
        let (from, to) = if back {
            (&mut self.past, &mut self.ahead)
        } else {
            (&mut self.ahead, &mut self.past)
        };
        if let Some(m) = from.pop() {
            to.push(now);
            (self.hole, self.sample, self.area) = (m.hole, m.sample, m.area);
            self.touch();
        }
    }

    pub(super) fn key(&mut self, key: Key, held: Modifiers) {
        if held.command {
            return;
        }
        match key {
            Key::B => self.kit = Kit::Sample,
            Key::L => self.kit = Kit::Lasso,
            Key::H => self.kit = Kit::Hand,
            Key::Z => self.kit = Kit::Zoom,
            Key::E => self.taking = !self.taking,
            Key::OpenBracket => self.size = (self.size / 1.15).max(1.0).floor().max(1.0),
            Key::CloseBracket => self.size = (self.size * 1.15).min(3000.0).ceil(),
            _ => {}
        }
    }
}
