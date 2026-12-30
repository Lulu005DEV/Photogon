//! The options bars of the Hand and Zoom tools.

use egui::Ui;

use super::Tool;
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::icons::{self, Icon};

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    if app.tools.current == Tool::Zoom {
        let out = &mut app.tools.options.zoom_out;
        let alt = ui.input(|i| i.modifiers.alt);
        for (icon, tip, to) in [
            (
                Icon::ZoomIn,
                "Zoom in: click the picture (Alt: zoom out)",
                false,
            ),
            (
                Icon::ZoomOut,
                "Zoom out: click the picture (Alt: zoom in)",
                true,
            ),
        ] {
            if icons::button(ui, icon, tip, (*out != alt) == to, 26.0).clicked() {
                *out = to;
            }
        }
        ui.separator();
    }
    let open = app.tab().is_some();
    ui.add_enabled_ui(open, |ui| {
        let ctx = ui.ctx().clone();
        if ui.button("100%").clicked() {
            app.run(&ctx, Command::ZoomActual);
        }
        if ui.button("Fit Screen").clicked() {
            app.run(&ctx, Command::ZoomFit);
        }
        if ui.button("Fill Screen").clicked()
            && let Some(tab) = app.tab_mut()
        {
            let (w, h) = (tab.doc.width, tab.doc.height);
            tab.view.cover(w, h);
        }
    });
}
