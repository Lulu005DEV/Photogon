//! Typing into the fields of panels and dialogs.

use egui::{Event, Key};
use egui_kittest::kittest::Queryable;

use super::App;

/// Types into a field: a click, everything selected, then the text.
pub fn type_into(h: &mut App, field: &str, text: &str) {
    h.get_by_label(field).click();
    super::frames(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.step();
    h.input_mut().events.push(Event::Text(text.into()));
    super::frames(h);
}
