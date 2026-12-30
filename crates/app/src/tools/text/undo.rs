//! Undo and redo inside a text session: Ctrl+Z takes back what was typed,
//! deleted or restyled since the text was opened, a step at a time.

use photogon_core::doc::TextSpec;

use super::{TextSession, spec_of};
use crate::app::PhotogonApp;

/// What a step changed; two of a kind in a row make one step.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Typing,
    Erasing,
    Styling,
}

#[derive(Clone)]
struct Moment {
    spec: TextSpec,
    caret: usize,
    anchor: usize,
}

#[derive(Default)]
pub struct Steps {
    past: Vec<Moment>,
    future: Vec<Moment>,
    last: Option<(Kind, usize)>,
}

impl Steps {
    /// Remembers `before`, unless the change goes on from the last one.
    pub(super) fn note(&mut self, s: (usize, usize), before: &TextSpec, after: &TextSpec) {
        let (old, new) = (before.char_count(), after.char_count());
        // What is typed over chosen letters begins a stretch of typing.
        let left = old - s.0.abs_diff(s.1).min(old);
        let kind = match (before.text == after.text, new > left) {
            (true, _) => Kind::Styling,
            (_, true) => Kind::Typing,
            _ => Kind::Erasing,
        };
        // A new word starts a new step.
        let word = after
            .text
            .chars()
            .nth(new.saturating_sub(1).min(s.0))
            .is_some_and(char::is_whitespace);
        let goes_on =
            self.last == Some((kind, old)) && s.0 == s.1 && !(kind == Kind::Typing && word)
                || (kind == Kind::Styling && self.last.is_some_and(|(k, _)| k == kind));
        if !goes_on {
            self.past.push(Moment {
                spec: before.clone(),
                caret: s.0,
                anchor: s.1,
            });
        }
        self.future.clear();
        self.last = Some((kind, new));
    }
}

/// Steps back, or forward again, in the text being typed.
pub(super) fn step(app: &mut PhotogonApp, back: bool) {
    let Some(id) = app.tools.text.as_ref().map(|s| s.layer) else {
        return;
    };
    let Some(spec) = spec_of(app, id) else {
        return;
    };
    let Some(s) = app.tools.text.as_mut() else {
        return;
    };
    let now = Moment {
        spec,
        caret: s.caret,
        anchor: s.anchor,
    };
    let steps = &mut s.steps;
    let (from, to) = if back {
        (&mut steps.past, &mut steps.future)
    } else {
        (&mut steps.future, &mut steps.past)
    };
    let Some(moment) = from.pop() else {
        return;
    };
    to.push(now);
    steps.last = None;
    let kept = std::mem::take(steps);
    super::update_text(app, id, |spec| *spec = moment.spec);
    if let Some(s) = app.tools.text.as_mut() {
        restore(s, kept, moment.caret, moment.anchor);
    }
}

fn restore(s: &mut TextSession, steps: Steps, caret: usize, anchor: usize) {
    s.steps = steps;
    (s.caret, s.anchor) = (caret, anchor);
    s.goal = None;
}
