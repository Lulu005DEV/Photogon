//! The brush, steps back and keys of the Liquify window.

use super::*;
use egui::{Key, Modifiers};
use photogon_core::filter::liquify::Brush;

/// How many strokes can be taken back.
pub(super) const STEPS: usize = 60;

impl Work {
    pub fn brush(&self) -> Brush {
        Brush {
            radius: self.size / 2.0,
            density: self.density / 100.0,
            pressure: self.pressure / 100.0,
            rate: self.rate / 100.0,
            pin: self.pin,
        }
    }

    /// Remembers the mesh as it is, before something changes it.
    pub(super) fn note(&mut self) {
        self.ahead.clear();
        self.past.push(self.mesh.clone());
        if self.past.len() > STEPS {
            self.past.remove(0);
        }
    }

    pub fn step(&mut self, back: bool) {
        let (from, to) = if back {
            (&mut self.past, &mut self.ahead)
        } else {
            (&mut self.ahead, &mut self.past)
        };
        if let Some(mesh) = from.pop() {
            to.push(std::mem::replace(&mut self.mesh, mesh));
        }
    }

    pub(super) fn key(&mut self, key: Key, held: Modifiers) {
        if held.command || held.alt {
            return;
        }
        match key {
            Key::OpenBracket => self.size = (self.size / 1.15).max(2.0).round(),
            Key::CloseBracket => self.size = (self.size * 1.15).min(15000.0).ceil(),
            Key::H => self.kit = Kit::Hand,
            Key::Z => self.kit = Kit::Zoom,
            _ => {
                if let Some(k) = side::TOOLS.iter().find(|t| t.1 == key) {
                    self.kit = k.0;
                }
            }
        }
    }
}
