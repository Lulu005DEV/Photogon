//! The keyboard in windows: it starts in the first number, stays inside the
//! window with Tab, and Enter and Escape answer the window.

use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{Context, Event, Id, Key, LayerId, Popup, Response, Ui};

fn wanted() -> Id {
    Id::unique("photogon-first-number")
}

fn typing() -> Id {
    Id::unique("photogon-number-typed-in")
}

/// Watches one window for a frame. Made before the window is drawn.
pub struct Keyboard {
    key: Id,
    /// Passes left in which the first number may still take the keyboard. A
    /// window is drawn unseen before it is shown.
    chances: u32,
    /// A list or the Color Picker is open and has Enter and Escape.
    taken: bool,
}

impl Keyboard {
    pub fn start(ctx: &Context, title: &str) -> Self {
        let (key, now) = (
            Id::unique("photogon-window").with(title),
            ctx.cumulative_pass_nr(),
        );
        let last: Option<(u64, u32)> = ctx.data(|d| d.get_temp(key));
        let chances = match last {
            Some((seen, left)) if seen + 2 >= now => left,
            _ => 4,
        };
        ctx.data_mut(|d| d.insert_temp(key, (now, chances)));
        if chances > 0 {
            ctx.data_mut(|d| d.insert_temp(wanted(), true));
        }
        Self {
            key,
            chances,
            taken: Popup::is_any_open(ctx) || crate::color_picker::is_open(ctx),
        }
    }

    /// Call after the window, with the layer it is on: `Some(true)` for Enter
    /// and `Some(false)` for Escape. What was typed into a number counts.
    pub fn answer(self, ctx: &Context, layer: Option<LayerId>) -> Option<bool> {
        self.hold(ctx, layer);
        let pressed = |key| !self.taken && ctx.input(|i| i.key_pressed(key));
        match (pressed(Key::Enter), pressed(Key::Escape)) {
            (_, true) => Some(false),
            (true, _) => Some(true),
            _ => None,
        }
    }

    /// Only keeps Tab inside the window.
    pub fn hold(&self, ctx: &Context, layer: Option<LayerId>) {
        if self.chances > 0 {
            let unused = ctx.data_mut(|d| d.remove_temp::<bool>(wanted())).is_some();
            let left = if unused { self.chances - 1 } else { 0 };
            let now = ctx.cumulative_pass_nr();
            ctx.data_mut(|d| d.insert_temp(self.key, (now, left)));
        }
        if let Some(layer) = layer {
            ctx.memory_mut(|m| m.set_modal_layer(layer));
        }
    }
}

/// Puts the keyboard in `number` if it is the first of a window that has just
/// opened and nothing else asked for it.
pub fn offer(ui: &Ui, number: &Response) {
    if !ui.is_enabled() || !ui.is_visible() {
        return;
    }
    let first = ui.data_mut(|d| d.remove_temp::<bool>(wanted())).is_some();
    if first && ui.memory(|m| m.focused().is_none()) {
        number.request_focus();
        // All of it chosen, so that typing replaces it.
        let all = CCursorRange::two(CCursor::default(), CCursor::new(usize::from(u8::MAX)));
        let mut state = TextEditState::default();
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), number.id);
    }
}

/// Call before a number is drawn. Space is never part of a number, so it
/// goes on moving the picture.
pub(super) fn leave_space(ui: &Ui) {
    let next = ui.next_auto_id();
    if ui.memory(|m| m.has_focus(next)) {
        ui.input_mut(|i| {
            i.events
                .retain(|e| !matches!(e, Event::Text(t) if t == " "))
        });
        let now = ui.ctx().cumulative_pass_nr();
        ui.data_mut(|d| d.insert_temp(typing(), now));
    }
}

/// Whether what has the keyboard is a number, or nothing has it.
pub fn space_is_free(ctx: &Context) -> bool {
    let number: Option<u64> = ctx.data(|d| d.get_temp(typing()));
    let now = ctx.cumulative_pass_nr();
    !ctx.egui_wants_keyboard_input() || number.is_some_and(|n| n + 1 >= now)
}
