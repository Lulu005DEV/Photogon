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
        self.steps.note(self.mesh.clone());
    }

    pub fn step(&mut self, back: bool) {
        if let Some(mesh) = self.steps.go(back, || self.mesh.clone()) {
            self.mesh = mesh;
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
