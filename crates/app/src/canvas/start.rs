//! What the picture area shows when no document is open: the recent files
//! and presets to start from.

use egui::{Button, FontId, Rect, RichText, ScrollArea, Ui, UiBuilder, vec2};

use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::dialogs::{NewDocument, presets::GROUPS};
use crate::files::file_name;
use crate::theme;

/// How many recent files the screen lists.
const RECENT_SHOWN: usize = 10;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui, area: Rect) {
    let width = area.width().min(640.0) - 24.0;
    let rect = Rect::from_center_size(area.center(), vec2(width, area.height() - 24.0));
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ui.set_width(width);
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                heading(ui);
                let ctx = ui.ctx().clone();
                ui.horizontal(|ui| {
                    for command in [Command::New, Command::Open] {
                        let button = Button::new(command.label());
                        if ui.add(button).clicked() {
                            app.run(&ctx, command);
                        }
                    }
                });
                ui.add_space(14.0);
                recent(app, ui);
                ui.add_space(14.0);
                presets(app, ui);
            });
    });
}

fn heading(ui: &mut Ui) {
    ui.add_space(24.0);
    ui.label(
        RichText::new("Photogon")
            .font(FontId::proportional(34.0))
            .color(theme::accent()),
    );
    ui.weak(crate::settings::keys(
        "Ctrl+N for a new document  ·  Ctrl+O to open one  ·  or drop a file here",
    ));
    ui.add_space(14.0);
}

fn recent(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.label(RichText::new("Recent").strong());
    if app.settings.recent.is_empty() {
        ui.weak("Files you open and save will be listed here.");
        return;
    }
    let ctx = ui.ctx().clone();
    for path in app.settings.recent.clone().into_iter().take(RECENT_SHOWN) {
        let name = file_name(&path);
        let response = ui
            .add(Button::new(&name).frame(false))
            .on_hover_text(path.display().to_string());
        if response.clicked() {
            app.open_path(&ctx, path);
        }
    }
}

fn presets(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.label(RichText::new("Start from a preset").strong());
    for (group, list) in GROUPS {
        ui.weak(group);
        ui.horizontal_wrapped(|ui| {
            for preset in list {
                if ui.button(preset.name).clicked() {
                    let doc =
                        NewDocument::from_preset(preset).create([app.foreground, app.background]);
                    app.new_untitled(doc);
                }
            }
        });
    }
}
