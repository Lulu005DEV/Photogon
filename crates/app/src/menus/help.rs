//! The Help menu.

use egui::Ui;

use super::item;
use crate::app::PhotogonApp;
use crate::commands::Command;

pub fn help_menu(app: &mut PhotogonApp, ui: &mut Ui) {
    item(app, ui, Command::CommandSearch);
    item(app, ui, Command::ShortcutList);
    ui.separator();
    item(app, ui, Command::SaveTestReport);
    item(app, ui, Command::CheckForUpdates);
    item(app, ui, Command::AboutPhotogon);
}
