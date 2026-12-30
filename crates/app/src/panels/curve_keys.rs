//! Keys for the curve graph. It takes them after a click on it, until a
//! click somewhere else, and before any shortcut sees them.

use egui::{Context, Id, Key, Modifiers, Response, Ui};

const KEYS: [Key; 9] = [
    Key::Delete,
    Key::Backspace,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::ArrowUp,
    Key::ArrowDown,
    Key::Plus,
    Key::Equals,
    Key::Minus,
];

#[derive(Clone, Default)]
struct State {
    on: bool,
    /// The last frame the graph was drawn in.
    seen: u64,
    waiting: Vec<(Key, bool)>,
}

fn id() -> Id {
    Id::unique("photogon-curve-keys")
}

/// Takes this frame's keys for the graph, if it has them.
pub fn take(ctx: &Context) {
    let mut state: State = ctx.data(|d| d.get_temp(id())).unwrap_or_default();
    let now = ctx.cumulative_frame_nr();
    if !state.on || state.seen + 1 < now || ctx.text_edit_focused() {
        return;
    }
    ctx.input_mut(|i| {
        for key in KEYS {
            for (mods, shift) in [(Modifiers::SHIFT, true), (Modifiers::NONE, false)] {
                for _ in 0..i.count_and_consume_key(mods, key) {
                    state.waiting.push((key, shift));
                }
            }
        }
    });
    ctx.data_mut(|d| d.insert_temp(id(), state));
}

/// Called while the graph is drawn: the keys pressed since the last time.
pub fn waiting(ui: &Ui, graph: &Response) -> Vec<(Key, bool)> {
    let mut state: State = ui.data(|d| d.get_temp(id())).unwrap_or_default();
    let (pressed, at) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos()));
    if pressed {
        state.on = at.is_some_and(|p| graph.rect.contains(p)) && graph.hovered();
    }
    let keys = std::mem::take(&mut state.waiting);
    state.seen = ui.ctx().cumulative_frame_nr();
    ui.data_mut(|d| d.insert_temp(id(), state));
    keys
}
