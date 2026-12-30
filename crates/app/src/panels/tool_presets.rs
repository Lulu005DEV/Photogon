//! The Tool Presets panel: the saved settings of the current tool, or of
//! every tool.

use egui::{Align2, Color32, FontId, Rect, Sense, Ui, pos2, vec2};

use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, SaveToolPreset};
use crate::icons::{self, Icon};
use crate::theme;
use crate::tools::tool_presets::{self as presets, ToolPreset};
use crate::tools::{Tool, finish_text};

const ROW: f32 = 26.0;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let mut only = !app.settings.panels.all_tool_presets;
    if ui.checkbox(&mut only, "Current Tool Only").changed() {
        app.settings.panels.all_tool_presets = !only;
    }
    ui.separator();
    let list = listed(app);
    if list.is_empty() {
        let tool = app.tools.current;
        ui.weak(if only {
            format!("No presets for the {} tool.", tool.label())
        } else {
            "No tool presets yet.".to_owned()
        });
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        for (tool, preset) in list {
            row(app, ui, tool, &preset);
        }
    });
    ui.separator();
    footer(app, ui);
}

/// The presets on show, by tool.
fn listed(app: &PhotogonApp) -> Vec<(Tool, ToolPreset)> {
    let all = app.settings.panels.all_tool_presets;
    Tool::ALL
        .iter()
        .filter(|&&t| all || t == app.tools.current)
        .flat_map(|&t| {
            let own = presets::of(&app.settings.tool_presets, t);
            own.iter().map(move |p| (t, p.clone()))
        })
        .collect()
}

fn row(app: &mut PhotogonApp, ui: &mut Ui, tool: Tool, preset: &ToolPreset) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let key = (tool, preset.name.clone());
    let on = app.workspace.tool_preset.as_ref() == Some(&key);
    let name = format!("{}: {}", tool.label(), preset.name);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &name));
    let fill = match (on, response.hovered()) {
        (true, _) => theme::accent_deep(),
        (false, true) => theme::hover(),
        _ => Color32::TRANSPARENT,
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    let icon = Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(17.0, 17.0));
    icons::paint(ui.painter(), icon, tool.icon(), theme::text_dim());
    ui.painter().with_clip_rect(rect).text(
        pos2(rect.left() + 28.0, rect.center().y),
        Align2::LEFT_CENTER,
        &name,
        FontId::proportional(13.0),
        theme::text(),
    );
    if response.clicked() {
        finish_text(app);
        app.tools.select(tool);
        app.use_tool_preset(preset);
        app.workspace.tool_preset = Some(key);
    }
}

/// Asks for a name for the current tool's settings.
pub fn new_preset(app: &mut PhotogonApp) {
    app.dialog = Some(Dialog::SaveToolPreset(SaveToolPreset {
        tool: app.tools.current,
        name: String::new(),
    }));
}

pub fn can_save(app: &PhotogonApp) -> bool {
    !presets::fields(app.tools.current).is_empty()
}

/// The chosen preset, if it is still there.
pub fn chosen(app: &PhotogonApp) -> Option<(Tool, String)> {
    let (tool, name) = app.workspace.tool_preset.clone()?;
    let known = presets::of(&app.settings.tool_presets, tool)
        .iter()
        .any(|p| p.name == name);
    known.then_some((tool, name))
}

pub fn delete(app: &mut PhotogonApp, (tool, name): (Tool, String)) {
    presets::delete(&mut app.settings.tool_presets, tool, &name);
    app.workspace.tool_preset = None;
}

fn footer(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.add_enabled_ui(can_save(app), |ui| {
            let tip = "New Tool Preset…";
            if icons::button(ui, Icon::Plus, tip, false, 24.0).clicked() {
                new_preset(app);
            }
        });
        let gone = chosen(app);
        ui.add_enabled_ui(gone.is_some(), |ui| {
            let tip = "Delete Tool Preset";
            if icons::button(ui, Icon::Trash, tip, false, 24.0).clicked()
                && let Some(gone) = gone
            {
                delete(app, gone);
            }
        });
    });
}
