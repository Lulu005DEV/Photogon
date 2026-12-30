//! What is said while OK waits for the final result.

use super::Preview;
use crate::jobs::Held;

impl Preview {
    /// OK was pressed, and the result is still on its way.
    pub fn is_waited_for(&self) -> bool {
        self.waiting.is_some()
    }

    /// What to say while it is.
    pub fn held(&self) -> Option<Held> {
        let (label, since) = self.waiting?;
        Some(Held {
            label: label.to_owned(),
            seconds: since.elapsed().as_secs_f32(),
            done: self.watch.done(),
        })
    }
}
