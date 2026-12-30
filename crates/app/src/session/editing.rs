//! Changes to a tab's document: one step of the history each.

use photogon_core::Document;
use photogon_core::history::History;
use photogon_core::mode::{Plate, plates_for};

use super::Tab;
use crate::color_picker::typed;

impl Tab {
    pub fn edit<R>(&mut self, label: &str, change: impl FnOnce(&mut Document) -> R) -> R {
        self.finish_gesture();
        typed::teach(&mut self.doc);
        let before = self.doc.clone();
        let result = change(&mut self.doc);
        self.conclude(label, &before);
        result
    }

    /// Makes what happened since `before` one step of the history.
    pub fn conclude(&mut self, label: &str, before: &Document) {
        self.doc.match_depth();
        if self.doc.info.mode != before.info.mode {
            // The picture has other channels now.
            self.proof.plate = None;
        }
        if let Some(plate) = self.only_channel() {
            self.doc.keep_channel(before, plate);
        }
        if !self.doc.is_light() {
            self.proof.exposure = 0.0;
        }
        self.note_selection(before);
        self.history.commit(label, before, &self.doc);
    }

    /// The one color channel that is chosen in the Channels panel: work on
    /// pixels changes no other.
    pub fn only_channel(&self) -> Option<Plate> {
        let plate = self.proof.plate?;
        plates_for(&self.doc.info.mode)
            .contains(&plate)
            .then_some(plate)
    }

    /// Starts a continuous change that becomes one undo step when finished.
    pub fn begin_gesture(&mut self, label: &str) {
        if self.gesture.is_none() {
            typed::teach(&mut self.doc);
            self.gesture = Some((label.to_owned(), self.doc.clone()));
        }
    }

    /// The document as it was when the current gesture began.
    pub fn gesture_start(&self) -> Option<&Document> {
        self.gesture.as_ref().map(|(_, doc)| doc)
    }

    pub fn finish_gesture(&mut self) {
        if let Some((label, before)) = self.gesture.take() {
            self.conclude(&label, &before);
        }
    }

    /// Abandons the gesture, restoring the starting document.
    pub fn cancel_gesture(&mut self) {
        if let Some((_, before)) = self.gesture.take() {
            self.doc = before;
        }
    }

    pub fn undo(&mut self) {
        self.finish_gesture();
        self.travel(History::undo);
    }

    pub fn redo(&mut self) {
        self.finish_gesture();
        self.travel(History::redo);
    }

    /// Moves through the history. Looking at one channel ends when the picture
    /// gets other ones.
    pub fn travel<R>(&mut self, go: impl FnOnce(&mut History, &mut Document) -> R) {
        let mode = self.doc.info.mode.clone();
        go(&mut self.history, &mut self.doc);
        if self.doc.info.mode != mode {
            self.proof.plate = None;
        }
    }
}
