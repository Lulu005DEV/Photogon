//! The steps back and forward of a window that takes over the screen.

/// How everything was before each change, oldest first, and what was undone.
#[derive(Clone)]
pub(super) struct Steps<M> {
    past: Vec<M>,
    ahead: Vec<M>,
    most: usize,
}

impl<M> Steps<M> {
    pub fn new(most: usize) -> Self {
        Self {
            past: Vec::new(),
            ahead: Vec::new(),
            most,
        }
    }

    /// Remembers how everything is, before something changes it.
    pub fn note(&mut self, now: M) {
        self.ahead.clear();
        self.past.push(now);
        if self.past.len() > self.most {
            self.past.remove(0);
        }
    }

    /// One step back, or forward: what was there then, in return for `now`.
    pub fn go(&mut self, back: bool, now: impl FnOnce() -> M) -> Option<M> {
        let (from, to) = if back {
            (&mut self.past, &mut self.ahead)
        } else {
            (&mut self.ahead, &mut self.past)
        };
        let then = from.pop()?;
        to.push(now());
        Some(then)
    }

    pub fn past(&self) -> &[M] {
        &self.past
    }

    /// Forgets the last step, which turned out to change nothing.
    pub fn forget(&mut self) {
        self.past.pop();
    }

    /// Whether there is something to undo and to redo.
    pub fn both(&self) -> (bool, bool) {
        (!self.past.is_empty(), !self.ahead.is_empty())
    }
}
