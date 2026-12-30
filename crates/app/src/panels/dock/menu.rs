//! The panel menu, and the menu on a tab or an icon.

use egui::Ui;

use crate::app::PhotogonApp;
use crate::panels::menus;
use crate::workspace::layout::{PanelId, Spot};

/// The menu at a panel's top right.
pub fn show(app: &mut PhotogonApp, ui: &mut Ui, id: PanelId) {
    ui.set_min_width(190.0);
    if menus::show(app, ui, id) {
        ui.separator();
    }
    closing(app, ui, id);
}

fn closing(app: &mut PhotogonApp, ui: &mut Ui, id: PanelId) {
    if ui.button("Close").clicked() {
        app.settings.layout.hide(id);
        ui.close();
    }
    if ui.button("Close Tab Group").clicked() {
        app.settings.layout.hide_group(id);
        ui.close();
    }
}

/// The menu you get by right-clicking a tab or an icon.
pub fn places(app: &mut PhotogonApp, ui: &mut Ui, id: PanelId) {
    closing(app, ui, id);
    let layout = &mut app.settings.layout;
    let Some((spot, _)) = layout.find(id) else {
        return;
    };
    let icon = layout.is_icon(spot);
    ui.separator();
    if !icon {
        let folded = layout.group(spot).is_some_and(|g| g.collapsed);
        let name = if folded { "Restore" } else { "Minimize" };
        if ui.button(name).clicked() {
            layout.toggle_collapsed(id);
            ui.close();
        }
    }
    if matches!(spot, Spot::Dock { .. }) {
        let name = if icon {
            "Expand Panels"
        } else {
            "Collapse to Icons"
        };
        if ui.button(name).clicked() {
            layout.toggle_icons(id);
            app.workspace.flyout = None;
            ui.close();
        }
    }
}
