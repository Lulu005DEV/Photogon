//! Smoothing: how the line follows the hand.

use serde::{Deserialize, Serialize};

use super::stroke::Stroke;
use crate::doc::Document;

/// The ways of Smoothing, all of which only count with an amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Smooth {
    /// The line is pulled along on a string: nothing is painted while the
    /// string is slack.
    pub pulled: bool,
    /// The line goes on to the pointer while that rests.
    pub catch_up: bool,
    /// The line goes on to the pointer when the button is let go.
    pub at_end: bool,
    /// Less smoothing the closer one looks.
    pub zoom: bool,
}

impl Default for Smooth {
    fn default() -> Self {
        Self {
            pulled: false,
            catch_up: true,
            at_end: false,
            zoom: true,
        }
    }
}

impl Stroke {
    /// The length of the string in pixels of the picture, when there is one.
    pub fn string(&self) -> Option<f32> {
        self.trail.string()
    }

    /// Where the line has come to, and where the pointer is.
    pub fn ends(&self) -> ((f32, f32), (f32, f32)) {
        (self.trail.last, self.trail.raw)
    }

    /// Lets the line catch up with a pointer that rests. Call it with the
    /// seconds since the last call while the button is down. True while there
    /// is some way to go.
    pub fn rest(&mut self, doc: &mut Document, seconds: f32) -> bool {
        let Some(to) = self.trail.rest(seconds) else {
            return false;
        };
        let dirty = self.walk(doc.canvas(), to, self.trail.pen);
        self.compose(doc, dirty);
        true
    }

    /// Ends the stroke: the line goes to the pointer if it is meant to.
    pub fn finish(&mut self, doc: &mut Document) {
        if let Some(to) = self.trail.ending() {
            let dirty = self.walk(doc.canvas(), to, self.trail.pen);
            self.compose(doc, dirty);
        }
        // A click that never moved.
        if !self.started {
            self.first_dab(doc, 0.0);
        }
    }
}
