//! Undo and redo. Each step stores only what changed: the tiles whose pointers
//! differ, edited layer properties, and added or removed layers.

mod delta;
mod optional;
mod pixels;
mod planes;

use delta::Delta;

use crate::doc::{Document, LayerId};
use crate::tile::rest::Round;

/// Oldest steps are dropped beyond this.
pub const DEFAULT_LIMIT: usize = 100;

struct Entry {
    label: String,
    serial: u64,
    delta: Delta,
}

pub struct History {
    done: Vec<Entry>,
    undone: Vec<Entry>,
    limit: usize,
    next_serial: u64,
    /// Serial identifying the state below the oldest kept entry.
    base: u64,
}

impl Default for History {
    fn default() -> Self {
        Self::with_limit(DEFAULT_LIMIT)
    }
}

impl History {
    pub fn with_limit(limit: usize) -> Self {
        Self {
            done: Vec::new(),
            undone: Vec::new(),
            limit: limit.max(1),
            next_serial: 1,
            base: 0,
        }
    }

    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Changes how many steps are kept. Steps over the new limit are dropped,
    /// oldest first; what is on screen does not change.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit.max(1);
        while self.done.len() > self.limit {
            self.base = self.done.remove(0).serial;
        }
    }

    /// Records the change from `before` to `after`. Returns false (and records
    /// nothing) if they are the same.
    pub fn commit(&mut self, label: &str, before: &Document, after: &Document) -> bool {
        let Some(delta) = Delta::between(before, after) else {
            return false;
        };
        self.done.push(Entry {
            label: label.to_owned(),
            serial: self.next_serial,
            delta,
        });
        self.next_serial += 1;
        self.undone.clear();
        while self.done.len() > self.limit {
            self.base = self.done.remove(0).serial;
        }
        true
    }

    pub fn undo(&mut self, doc: &mut Document) -> bool {
        let Some(entry) = self.done.pop() else {
            return false;
        };
        entry.delta.apply(doc, false);
        self.undone.push(entry);
        true
    }

    pub fn redo(&mut self, doc: &mut Document) -> bool {
        let Some(entry) = self.undone.pop() else {
            return false;
        };
        entry.delta.apply(doc, true);
        self.done.push(entry);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Identifies the current state, for "unsaved changes" tracking.
    pub fn state(&self) -> u64 {
        self.done.last().map_or(self.base, |e| e.serial)
    }

    /// The layer the last step painted on, if that step changed nothing but
    /// that layer's pixels (a filter, a stroke, a fill): what Fade can soften.
    pub fn last_pixel_layer(&self) -> Option<LayerId> {
        self.done.last()?.delta.pixels_only()
    }

    /// The name of the step in effect last.
    pub fn last_label(&self) -> Option<&str> {
        self.done.last().map(|e| e.label.as_str())
    }

    /// Step names oldest first; the first `applied()` of them are in effect.
    pub fn labels(&self) -> impl Iterator<Item = &str> {
        let undone = self.undone.iter().rev();
        self.done.iter().chain(undone).map(|e| e.label.as_str())
    }

    pub fn applied(&self) -> usize {
        self.done.len()
    }

    /// Lets every step go. What is on screen stays, and whether it is saved.
    pub fn purge(&mut self) {
        self.base = self.state();
        self.done.clear();
        self.undone.clear();
    }

    /// Undoes or redoes until exactly `applied` steps are in effect.
    pub fn jump(&mut self, doc: &mut Document, applied: usize) {
        while self.done.len() > applied && self.undo(doc) {}
        while self.done.len() < applied && self.redo(doc) {}
    }

    /// Sends tiles of the steps to the scratch disk, the oldest first.
    pub fn rest(&mut self, round: &mut Round) {
        let all = self.done.iter_mut().chain(self.undone.iter_mut().rev());
        all.for_each(|e| e.delta.rest(round));
    }

    /// Number of pixel tiles held by all steps (for memory diagnostics).
    pub fn stored_tiles(&self) -> usize {
        let all = self.done.iter().chain(&self.undone);
        all.map(|e| e.delta.stored_tiles()).sum()
    }
}
