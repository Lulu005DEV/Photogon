//! Options bar > Presets > Save: names the current settings of a tool.

use egui::{Context, TextEdit};

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::tools::Tool;
use crate::tools::tool_presets as presets;

pub struct SaveToolPreset {
    pub tool: Tool,
    pub name: String,
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut SaveToolPreset) -> Outcome {
    let name = d.name.trim().to_owned();
    let choice = frame(
        ctx,
        &format!("Save {} preset", d.tool.label()),
        "Save",
        |ui| {
            ui.horizontal(|ui| {
                let label = ui.label("Name");
                ui.add(TextEdit::singleline(&mut d.name).desired_width(220.0))
                    .labelled_by(label.id)
                    .request_focus();
            });
            let replaces = presets::of(&app.settings.tool_presets, d.tool)
                .iter()
                .any(|p| p.name == name);
            if replaces && !name.is_empty() {
                ui.weak("A preset with this name exists and will be replaced.");
            }
        },
    );
    match choice {
        Some(true) if !name.is_empty() => {
            let preset = app.capture_tool(d.tool, &name);
            presets::save(&mut app.settings.tool_presets, d.tool, preset);
            Outcome::Close
        }
        Some(true) | None => Outcome::Keep,
        Some(false) => Outcome::Close,
    }
}
