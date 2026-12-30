//! What the History Brush and the Art History Brush paint from: the state
//! the document was opened in, one of its snapshots, or an earlier step of
//! its history.

use photogon_core::Document;

use crate::session::Tab;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HistorySource {
    #[default]
    Opened,
    Snapshot(usize),
    /// The state after this many undo steps (0 is the opened state).
    Step(usize),
}

impl Tab {
    /// The chosen source as a document of its own. A history step is
    /// rebuilt by stepping the history there and back, which swaps changed
    /// tiles only. `None` if the source no longer exists.
    pub fn source_copy(&mut self) -> Option<Document> {
        match self.history_source {
            HistorySource::Opened => Some(self.opened.clone()),
            HistorySource::Snapshot(i) => self.snapshots.get(i).map(|s| s.doc.clone()),
            HistorySource::Step(step) => {
                self.finish_gesture();
                if step > self.history.labels().count() {
                    return None;
                }
                let now = self.history.applied();
                self.history.jump(&mut self.doc, step);
                let copy = self.doc.clone();
                self.history.jump(&mut self.doc, now);
                Some(copy)
            }
        }
    }

    /// Chooses a history step as the source (step 0 is the opened state).
    pub fn use_step_as_source(&mut self, step: usize) {
        self.history_source = match step {
            0 => HistorySource::Opened,
            n => HistorySource::Step(n),
        };
    }

    pub fn source_name(&self) -> String {
        match self.history_source {
            HistorySource::Snapshot(i) if i < self.snapshots.len() => {
                self.snapshots[i].name.clone()
            }
            HistorySource::Step(n) => match self.history.labels().nth(n - 1) {
                Some(label) => format!("Step {n}: {label}"),
                None => "Opened state".to_owned(),
            },
            _ => "Opened state".to_owned(),
        }
    }

    /// Removes a snapshot, keeping the chosen source pointing at the same one.
    pub fn delete_snapshot(&mut self, index: usize) {
        if index >= self.snapshots.len() {
            return;
        }
        self.snapshots.remove(index);
        self.history_source = match self.history_source {
            HistorySource::Snapshot(i) if i == index => HistorySource::Opened,
            HistorySource::Snapshot(i) if i > index => HistorySource::Snapshot(i - 1),
            other => other,
        };
    }
}
