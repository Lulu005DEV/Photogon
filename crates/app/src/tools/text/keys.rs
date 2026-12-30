//! The keyboard while text is being edited on the canvas.

use egui::{Context, Event, Key, Modifiers};

use super::{TextSession, cancel_text, editing, finish_text, quotes, refresh_layout, update_text};
use crate::app::PhotogonApp;

pub(super) fn handle(app: &mut PhotogonApp, ctx: &Context) {
    // A number box in a panel has the keyboard while it is being typed in.
    // The key that closes the box still belongs to the box.
    if ctx.egui_wants_keyboard_input() || app.tools.elsewhere {
        return;
    }
    // An open menu or list has these two for itself.
    let listing = app.tools.listing;
    let events = ctx.input(|i| i.events.clone());
    for event in events {
        if app.tools.text.is_none() {
            return;
        }
        match event {
            Event::Key {
                key: Key::Escape | Key::Enter,
                ..
            } if listing => {}
            Event::Text(t) => {
                let typed: String = t.chars().filter(|c| !c.is_control()).collect();
                let typed = quotes::typed(app, typed);
                insert(app, &typed);
            }
            Event::Paste(s) => insert(app, &s.replace('\r', "")),
            Event::Copy => copy(app, ctx, false),
            Event::Cut => copy(app, ctx, true),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => press(app, key, modifiers),
            _ => {}
        }
    }
}

fn press(app: &mut PhotogonApp, key: Key, m: Modifiers) {
    match key {
        Key::Escape => cancel_text(app),
        Key::Enter if m.command => finish_text(app),
        Key::Enter => insert(app, "\n"),
        Key::Backspace => erase(app, false, m.command),
        Key::Delete => erase(app, true, m.command),
        Key::ArrowLeft => horizontal(app, false, m),
        Key::ArrowRight => horizontal(app, true, m),
        Key::ArrowUp => vertical(app, false, m),
        Key::ArrowDown => vertical(app, true, m),
        Key::Home => line_end(app, false, m),
        Key::End => line_end(app, true, m),
        Key::A if m.command => select_all(app),
        Key::Z if m.command => super::undo::step(app, !m.shift),
        _ => {}
    }
}

fn editable(app: &PhotogonApp) -> bool {
    editing(app).is_some_and(|(_, layer, _)| !layer.props.locks.pixels)
}

/// Types `text` over the selection.
pub fn insert(app: &mut PhotogonApp, text: &str) {
    if text.is_empty() || !editable(app) {
        return;
    }
    let Some((id, range, pending)) = app
        .tools
        .text
        .as_ref()
        .map(|s| (s.layer, s.selection(), s.pending.clone()))
    else {
        return;
    };
    let n = text.chars().count();
    update_text(app, id, |spec| {
        spec.replace(range.clone(), text);
        if !pending.is_empty() {
            spec.style_range(range.start..range.start + n, &pending);
        }
    });
    if let Some(s) = app.tools.text.as_mut() {
        s.put(range.start + n, false);
        s.goal = None;
    }
}

fn erase(app: &mut PhotogonApp, forward: bool, word: bool) {
    if !editable(app) {
        return;
    }
    let Some((id, session)) = app.tools.text.as_ref().map(|s| (s.layer, s.selection())) else {
        return;
    };
    let Some(caret) = app.tools.text.as_ref().map(|s| s.caret) else {
        return;
    };
    let total = editing(app).map_or(0, |(_, _, s)| s.char_count());
    let range = if !session.is_empty() {
        session
    } else {
        let spec = editing(app).map(|(_, _, s)| s.clone());
        let to = match (&spec, forward, word) {
            (Some(s), _, true) => s.word_step(caret, forward),
            (_, true, _) => (caret + 1).min(total),
            (_, false, _) => caret.saturating_sub(1),
        };
        caret.min(to)..caret.max(to)
    };
    if range.is_empty() {
        return;
    }
    update_text(app, id, |s| s.replace(range.clone(), ""));
    if let Some(s) = app.tools.text.as_mut() {
        s.put(range.start, false);
        s.goal = None;
    }
}

fn horizontal(app: &mut PhotogonApp, forward: bool, m: Modifiers) {
    let Some(spec) = editing(app).map(|(_, _, s)| s.clone()) else {
        return;
    };
    let Some(s) = app.tools.text.as_mut() else {
        return;
    };
    let sel = s.selection();
    let target = match (sel.is_empty() || m.shift, forward, m.command) {
        (false, true, _) => sel.end,
        (false, false, _) => sel.start,
        (true, _, true) => spec.word_step(s.caret, forward),
        (true, true, false) => (s.caret + 1).min(spec.char_count()),
        (true, false, false) => s.caret.saturating_sub(1),
    };
    s.put(target, m.shift);
    s.goal = None;
}

fn vertical(app: &mut PhotogonApp, down: bool, m: Modifiers) {
    refresh_layout(app);
    let total = editing(app).map_or(0, |(_, _, s)| s.char_count());
    let Some(s) = app.tools.text.as_mut() else {
        return;
    };
    let Some(layout) = s.layout.as_ref().map(|(_, l)| l) else {
        return;
    };
    if layout.vertical {
        // Up and down walk along the column.
        let target = if down {
            (s.caret + 1).min(total)
        } else {
            s.caret.saturating_sub(1)
        };
        s.put(target, m.shift);
        return;
    }
    let Some((_, x)) = layout.caret(s.caret) else {
        return;
    };
    let goal = s.goal.unwrap_or(x);
    let target = layout.step_line(s.caret, down, goal, total);
    s.put(target, m.shift);
    s.goal = Some(goal);
}

fn line_end(app: &mut PhotogonApp, end: bool, m: Modifiers) {
    refresh_layout(app);
    let total = editing(app).map_or(0, |(_, _, s)| s.char_count());
    let Some(s) = app.tools.text.as_mut() else {
        return;
    };
    let target = match (
        m.command,
        s.layout.as_ref().map(|(_, l)| l.line_span(s.caret)),
    ) {
        (true, _) => {
            if end {
                total
            } else {
                0
            }
        }
        (false, Some((first, last))) => {
            if end {
                last
            } else {
                first
            }
        }
        (false, None) => s.caret,
    };
    s.put(target, m.shift);
    s.goal = None;
}

fn select_all(app: &mut PhotogonApp) {
    let total = editing(app).map_or(0, |(_, _, s)| s.char_count());
    if let Some(s) = app.tools.text.as_mut() {
        (s.anchor, s.caret) = (0, total);
    }
}

/// The selected characters as text.
pub fn selected_text(app: &PhotogonApp) -> String {
    let (Some((_, _, spec)), Some(s)) = (editing(app), app.tools.text.as_ref()) else {
        return String::new();
    };
    spec.text
        .chars()
        .skip(s.selection().start)
        .take(s.selection().len())
        .collect()
}

fn copy(app: &mut PhotogonApp, ctx: &Context, cut: bool) {
    let text = selected_text(app);
    if text.is_empty() {
        return;
    }
    ctx.copy_text(text);
    if cut {
        erase(app, true, false);
    }
}

impl TextSession {
    /// Whether any characters are selected.
    pub fn has_selection(&self) -> bool {
        self.caret != self.anchor
    }
}
