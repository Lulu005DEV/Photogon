//! The "Lock" strip above the layer list.

use egui::Ui;

use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::icons::{self, Icon};

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    // A Background shows the locks it always has, and they cannot change.
    let Some((locks, background)) = app
        .tab()
        .and_then(|t| t.doc.active_layer())
        .map(|l| (l.locks(), l.is_background()))
    else {
        return;
    };
    ui.horizontal(|ui| {
        ui.weak("Lock:");
        ui.spacing_mut().item_spacing.x = 2.0;
        for (command, icon, on) in [
            (Command::LockTransparency, Icon::Checker, locks.transparency),
            (Command::LockPixels, Icon::Brush, locks.pixels),
            (Command::LockPosition, Icon::Move, locks.position),
            (Command::LockAll, Icon::Lock, locks.all()),
        ] {
            let tip = match command {
                Command::LockTransparency => "Lock transparent pixels ( / )",
                other => other.label(),
            };
            let enabled = command.enabled(app) && !background;
            ui.add_enabled_ui(enabled, |ui| {
                if icons::button(ui, icon, tip, on, 22.0).clicked() {
                    let ctx = ui.ctx().clone();
                    app.run(&ctx, command);
                }
            });
        }
        super::header::fill(app, ui);
    });
}
