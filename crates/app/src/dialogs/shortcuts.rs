//! The shortcut list inside Preferences, and capturing a new key press.

use egui::{Context, Event, Key, KeyboardShortcut, Modifiers, ScrollArea, TextEdit, Ui};

use super::palette;
use super::preferences::Preferences;
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::settings::survives_saving;

const ROW: f32 = 24.0;

/// While a command is waiting for a key, takes the next key press (with the
/// modifiers held) as its shortcut. Escape gives up.
pub fn capture(app: &mut PhotogonApp, ctx: &Context, prefs: &mut Preferences) {
    let Some(command) = prefs.capturing else {
        return;
    };
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        prefs.capturing = None;
        return;
    }
    let pressed = ctx.input(|i| {
        i.events.iter().find_map(|e| match e {
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => Some((*key, *modifiers)),
            _ => None,
        })
    });
    let Some((key, held)) = pressed else {
        return;
    };
    let modifiers = Modifiers {
        command: held.command,
        alt: held.alt,
        shift: held.shift,
        ..Modifiers::NONE
    };
    let shortcut = KeyboardShortcut::new(modifiers, key);
    if !survives_saving(&shortcut) {
        prefs.note = Some("That key cannot be saved in the settings file.".into());
        return;
    }
    let text = crate::settings::shortcut_text(ctx, &shortcut);
    prefs.note = app
        .keymap
        .assign(command, Some(shortcut))
        .map(|other| format!("{} no longer has {text}.", other.label()));
    prefs.capturing = None;
}

pub fn section(app: &mut PhotogonApp, ui: &mut Ui, prefs: &mut Preferences) {
    ui.horizontal(|ui| {
        let label = ui.label("Shortcuts");
        let edit = TextEdit::singleline(&mut prefs.search).hint_text("Filter commands");
        ui.add(edit).labelled_by(label.id);
    });
    if let Some(note) = &prefs.note {
        ui.colored_label(crate::theme::accent(), note);
    }
    let list = palette::matches(&prefs.search);
    ScrollArea::vertical()
        .id_salt("shortcut-list")
        .max_height(240.0)
        .min_scrolled_height(240.0)
        .show_rows(ui, ROW, list.len(), |ui, range| {
            for &command in &list[range] {
                row(app, ui, prefs, command);
            }
        });
}

fn row(app: &mut PhotogonApp, ui: &mut Ui, prefs: &mut Preferences, command: Command) {
    ui.horizontal(|ui| {
        ui.set_height(ROW);
        ui.label(command.label());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Reset").clicked() {
                app.keymap.reset(command);
            }
            if ui.small_button("Clear").clicked() {
                app.keymap.assign(command, None);
            }
            let waiting = prefs.capturing == Some(command);
            let text = if waiting {
                "Press keys…".to_owned()
            } else {
                app.keymap.first(command).map_or_else(
                    || "none".to_owned(),
                    |s| crate::settings::shortcut_text(ui.ctx(), s),
                )
            };
            if ui.selectable_label(waiting, text).clicked() {
                prefs.capturing = (!waiting).then_some(command);
                prefs.note = None;
            }
        });
    });
}
