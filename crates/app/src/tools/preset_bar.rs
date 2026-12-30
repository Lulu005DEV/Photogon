//! The tool at the start of the options bar, with its presets behind it.

use egui::{Popup, Rect, Response, Role, Sense, Shape, Stroke, Ui, WidgetInfo, pos2, vec2};

use super::Tool;
use super::tool_presets as presets;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, SaveToolPreset};
use crate::{icons, theme};

const NONE: &str = "This tool has no settings to save.";

pub fn menu(app: &mut PhotogonApp, ui: &mut Ui) {
    let tool = app.tools.current;
    let has_settings = !presets::fields(tool).is_empty();
    let button = ui.add_enabled_ui(has_settings, |ui| {
        let response = picture(ui, tool);
        Popup::menu(&response).show(|ui| entries(app, ui, tool));
        response.on_hover_text(format!("{} presets", tool.full_name()))
    });
    if !has_settings {
        button.response.on_disabled_hover_text(NONE);
    }
}

/// The tool's own picture with a small arrow, as a button.
fn picture(ui: &mut Ui, tool: Tool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(40.0, 26.0), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, "Presets"));
    if response.hovered() && enabled {
        ui.painter().rect_filled(rect, 5.0, theme::hover());
    }
    let place = Rect::from_min_size(rect.min + vec2(3.0, 2.0), vec2(22.0, 22.0));
    icons::paint(ui.painter(), place, tool.icon(), theme::text());
    if enabled {
        let c = pos2(rect.right() - 8.0, rect.center().y);
        let arrow = vec![
            c + vec2(-3.5, -2.0),
            c + vec2(3.5, -2.0),
            c + vec2(0.0, 2.5),
        ];
        let arrow = Shape::convex_polygon(arrow, theme::text_dim(), Stroke::NONE);
        ui.painter().add(arrow);
    }
    response
}

fn entries(app: &mut PhotogonApp, ui: &mut Ui, tool: Tool) {
    if ui.button("Factory settings").clicked() {
        presets::apply(&presets::factory(tool), &mut app.tools.options);
        ui.close();
    }
    let saved: Vec<_> = presets::of(&app.settings.tool_presets, tool).to_vec();
    if !saved.is_empty() {
        ui.separator();
    }
    for preset in &saved {
        if ui.button(&preset.name).clicked() {
            app.use_tool_preset(preset);
            ui.close();
        }
    }
    ui.separator();
    if ui.button("Save Current Settings as Preset…").clicked() {
        app.dialog = Some(Dialog::SaveToolPreset(SaveToolPreset {
            tool,
            name: String::new(),
        }));
        ui.close();
    }
    ui.add_enabled_ui(!saved.is_empty(), |ui| {
        ui.menu_button("Delete Preset", |ui| {
            for preset in &saved {
                if ui.button(&preset.name).clicked() {
                    presets::delete(&mut app.settings.tool_presets, tool, &preset.name);
                    ui.close();
                }
            }
        });
    });
}
