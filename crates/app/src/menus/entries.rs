//! Menu entries that run a command.

use egui::{Button, Ui};

use super::ticked;
use crate::app::PhotogonApp;
use crate::commands::{Command, reasons};

/// A menu entry that is ticked while its setting is on.
pub fn toggle(app: &mut PhotogonApp, ui: &mut Ui, command: Command, on: bool, hint: &str) {
    if app.settings.menus.is_hidden(command) {
        return;
    }
    let name = app.plain_name(command.label(), crate::models::helps(command));
    let button = with_shortcut(app, ui, Button::new(name), command);
    let response = ticked(ui, command.enabled(app), on, name, button);
    if response.on_hover_text(hint).clicked() {
        let ctx = ui.ctx().clone();
        app.run(&ctx, command);
        ui.close();
    }
}

/// The same under another name than the command's own.
pub fn toggle_named(app: &mut PhotogonApp, ui: &mut Ui, command: Command, name: &str, on: bool) {
    let button = with_shortcut(app, ui, Button::new(name), command);
    if ticked(ui, command.enabled(app), on, name, button).clicked() {
        let ctx = ui.ctx().clone();
        app.run(&ctx, command);
        ui.close();
    }
}

/// Writes a command's shortcut at the right of its menu entry.
pub fn with_shortcut<'a>(
    app: &PhotogonApp,
    ui: &Ui,
    button: Button<'a>,
    command: Command,
) -> Button<'a> {
    match app.keymap.first(command) {
        Some(s) => button.shortcut_text(crate::settings::shortcut_text(ui.ctx(), s)),
        None => button,
    }
}

/// A menu entry for a command, greyed out when it cannot run.
pub fn item(app: &mut PhotogonApp, ui: &mut Ui, command: Command) {
    if app.settings.menus.is_hidden(command) {
        return;
    }
    let name = app.plain_name(command.label(), crate::models::helps(command));
    let button = with_shortcut(app, ui, Button::new(name), command);
    let on = command.enabled(app);
    let mut response = ui.add_enabled(on, button);
    if !on && let Some(why) = reasons::why(command, app) {
        response = response.on_disabled_hover_text(why);
    }
    if response.clicked() {
        let ctx = ui.ctx().clone();
        app.run(&ctx, command);
        ui.close();
    }
}

/// A command under another name than it has elsewhere.
pub fn named(app: &mut PhotogonApp, ui: &mut Ui, command: Command, name: &str) {
    if app.settings.menus.is_hidden(command) {
        return;
    }
    let button = with_shortcut(app, ui, Button::new(name), command);
    let on = command.enabled(app);
    let mut response = ui.add_enabled(on, button);
    if !on && let Some(why) = reasons::why(command, app) {
        response = response.on_disabled_hover_text(why);
    }
    if response.clicked() {
        let ctx = ui.ctx().clone();
        app.run(&ctx, command);
        ui.close();
    }
}

pub(crate) fn items(app: &mut PhotogonApp, ui: &mut Ui, commands: &[Command]) {
    for &command in commands {
        item(app, ui, command);
    }
}
