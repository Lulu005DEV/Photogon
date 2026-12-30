//! Snapshots: copies of a document kept under a name until its tab closes.

use crate::session::{Snapshot, Tab};

impl Tab {
    /// Keeps the document as it is now.
    pub fn add_snapshot(&mut self) {
        self.finish_gesture();
        self.snapshot_count += 1;
        let name = format!("Snapshot {}", self.snapshot_count);
        self.snapshots.push(Snapshot {
            name,
            doc: self.doc.clone(),
        });
    }

    /// Returns to a snapshot as one undo step.
    pub fn restore_snapshot(&mut self, index: usize) {
        let Some(snapshot) = self.snapshots.get(index) else {
            return;
        };
        let (label, saved) = (format!("Restore {}", snapshot.name), snapshot.doc.clone());
        self.edit(&label, |doc| doc.restore_from(&saved));
    }
}
