//! Steps back, keys and tools of the Vanishing Point window.

use super::*;
use egui::{Key, Modifiers};
use photogon_core::Pixels;
use photogon_core::vanish::{Float, Planes};

/// A moment to go back to.
#[derive(Clone)]
pub(super) struct Moment {
    pub(super) planes: Vec<Planes>,
    pub(super) pixels: Pixels,
    pub(super) float: Option<(usize, Float)>,
    pub(super) area: Option<(usize, [f64; 4])>,
}

pub(super) const STEPS: usize = 60;

impl Work {
    pub(super) fn moment(&self) -> Moment {
        Moment {
            planes: self.planes.clone(),
            pixels: self.pixels.clone(),
            float: self.marquee.float.clone(),
            area: self.marquee.area,
        }
    }

    /// Remembers how everything is, before something changes it.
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
            (self.planes, self.pixels) = (m.planes, m.pixels);
            (self.marquee.float, self.marquee.area) = (m.float, m.area);
            self.chosen = None;
            self.fold();
        }
    }

    pub fn take_kit(&mut self, kit: Kit) {
        let floats = matches!(kit, Kit::Marquee | Kit::Transform | Kit::Hand | Kit::Zoom);
        if !floats {
            self.lay_down();
        }
        self.kit = kit;
        self.corners.clear();
        self.held = None;
        self.note = "";
    }

    /// What is copied from: the layer, or the whole picture over an empty one.
    pub(super) fn source(&self) -> &Pixels {
        self.all.as_ref().unwrap_or(&self.pixels)
    }

    pub(super) fn key(&mut self, key: Key, held: Modifiers) {
        if held.command {
            match key {
                Key::D => self.marquee.area = None,
                Key::T => self.take_kit(Kit::Transform),
                _ => {}
            }
            return;
        }
        match key {
            Key::V => self.take_kit(Kit::Edit),
            Key::C => self.take_kit(Kit::Create),
            Key::M => self.take_kit(Kit::Marquee),
            Key::S => self.take_kit(Kit::Stamp),
            Key::B => self.take_kit(Kit::Brush),
            Key::T => self.take_kit(Kit::Transform),
            Key::I => self.take_kit(Kit::Eyedropper),
            Key::H => self.take_kit(Kit::Hand),
            Key::Z => self.take_kit(Kit::Zoom),
            Key::OpenBracket => self.squares_or_size(1.0 / 1.15),
            Key::CloseBracket => self.squares_or_size(1.15),
            Key::Delete | Key::Backspace => self.delete(),
            _ => {}
        }
    }

    pub(super) fn squares_or_size(&mut self, by: f32) {
        if matches!(self.kit, Kit::Edit | Kit::Create) {
            self.squares = (self.squares / by).round().clamp(2.0, 60.0);
        } else {
            self.brush.size = (self.brush.size * by).clamp(1.0, 2000.0).round();
        }
    }

    pub(super) fn delete(&mut self) {
        if !self.corners.is_empty() {
            self.corners.pop();
        } else if self.marquee.float.is_some() {
            self.note_step();
            self.marquee.float = None;
        } else if self.kit == Kit::Edit {
            self.drop_plane();
        }
    }
}
