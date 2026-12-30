//! The line at the bottom of a window, and the keys all of them share.

use egui::{Align, Button, Context, Event, Key, Layout, Modifiers, Panel, RichText, Ui};

use super::Easel;
use crate::theme;

/// What was asked for by a button or a key.
#[derive(Default)]
pub struct Asked {
    /// OK or Cancel.
    pub answer: Option<bool>,
    pub undo: bool,
    pub redo: bool,
    /// The keys that are left for the window itself.
    pub keys: Vec<(Key, Modifiers)>,
}

/// Reads the keys. None are read while something is being typed, or a dialog
/// is open.
pub fn keys(ctx: &Context, easel: &mut Easel, idle: bool) -> Asked {
    let mut out = Asked::default();
    if !idle || ctx.egui_wants_keyboard_input() {
        return out;
    }
    let pressed: Vec<(Key, Modifiers)> = ctx.input(|i| {
        let key = |e: &Event| match e {
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => Some((*key, *modifiers)),
            _ => None,
        };
        i.events.iter().filter_map(key).collect()
    });
    // An open list has Escape and Enter for itself.
    let listing = egui::Popup::is_any_open(ctx);
    for (key, held) in pressed {
        match (key, held.command) {
            (Key::Escape, _) if !listing => out.answer = Some(false),
            (Key::Enter, _) if !listing => out.answer = Some(true),
            (Key::Z, true) if held.shift => out.redo = true,
            (Key::Z, true) => out.undo = true,
            (Key::Num0, true) if !held.alt => easel.fit(),
            (Key::Num0 | Key::Num1, true) => easel.zoom_to(1.0),
            (Key::Plus | Key::Equals, true) => easel.zoom_to(easel.view.zoom * 1.5),
            (Key::Minus, true) => easel.zoom_to(easel.view.zoom / 1.5),
            _ => out.keys.push((key, held)),
        }
    }
    out
}

/// The line itself. `steps` is whether there is something to undo and redo.
pub fn show(
    ui: &mut Ui,
    easel: &mut Easel,
    name: &str,
    hint: &str,
    steps: (bool, bool),
    out: &mut Asked,
) {
    Panel::bottom(egui::Id::unique(("stage-foot", name)))
        .exact_size(36.0)
        .show(ui, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let ok = Button::new(RichText::new("OK").color(theme::accent()));
                if ui.add(ok).clicked() {
                    out.answer = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    out.answer = Some(false);
                }
                ui.separator();
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.colored_label(theme::accent(), name);
                    ui.separator();
                    if ui
                        .button("Fit")
                        .on_hover_text(crate::settings::keys("Ctrl+0"))
                        .clicked()
                    {
                        easel.fit();
                    }
                    if ui
                        .button("100%")
                        .on_hover_text(crate::settings::keys("Ctrl+1"))
                        .clicked()
                    {
                        easel.zoom_to(1.0);
                    }
                    ui.label(format!("{:.0}%", easel.view.zoom * 100.0));
                    ui.separator();
                    out.undo |= ui.add_enabled(steps.0, Button::new("Undo")).clicked();
                    out.redo |= ui.add_enabled(steps.1, Button::new("Redo")).clicked();
                    ui.separator();
                    ui.add(
                        egui::Label::new(RichText::new(crate::settings::keys(hint)).weak())
                            .truncate(),
                    );
                });
            });
        });
}
