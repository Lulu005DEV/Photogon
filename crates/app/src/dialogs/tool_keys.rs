//! Window > Tool Keys: extra keys that choose a tool.

use egui::{ComboBox, Context, Key};

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::tools::{Tool, extra_keys};

pub struct ToolKeys {
    tool: Tool,
    key: Key,
    note: Option<String>,
}

impl Default for ToolKeys {
    fn default() -> Self {
        Self {
            tool: Tool::Lasso,
            key: Key::N,
            note: None,
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut ToolKeys) -> Outcome {
    let choice = frame(ctx, "Tool Keys", "Done", |ui| {
        ui.weak("An extra key chooses a tool straight away. The letters that start groups (V, M, L ...) keep working.");
        ui.horizontal(|ui| {
            let label = ui.label("Tool");
            ComboBox::from_id_salt("tool-keys-tool")
                .selected_text(d.tool.label())
                .show_ui(ui, |ui| {
                    for &t in Tool::ALL {
                        ui.selectable_value(&mut d.tool, t, t.label());
                    }
                })
                .response
                .labelled_by(label.id);
            let label = ui.label("Key");
            ComboBox::from_id_salt("tool-keys-key")
                .width(60.0)
                .selected_text(d.key.name())
                .show_ui(ui, |ui| {
                    for k in extra_keys::available(&app.keymap) {
                        ui.selectable_value(&mut d.key, k, k.name());
                    }
                })
                .response
                .labelled_by(label.id);
            if ui.button("Assign").clicked() {
                d.note = extra_keys::assign(&mut app.settings, &app.keymap, d.tool, d.key).err();
            }
        });
        if let Some(note) = &d.note {
            ui.colored_label(crate::theme::accent(), note);
        }
        ui.separator();
        let given: Vec<(String, String)> = app
            .settings
            .tool_keys
            .iter()
            .map(|(t, k)| (t.clone(), k.clone()))
            .collect();
        if given.is_empty() {
            ui.weak("No extra keys yet.");
        }
        for (label, key) in given {
            ui.horizontal(|ui| {
                ui.label(format!("{label}: {key}"));
                let remove = ui.small_button("Remove");
                remove.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        format!("Remove key for {label}"),
                    )
                });
                if remove.clicked()
                    && let Some(tool) = Tool::from_label(&label)
                {
                    extra_keys::clear(&mut app.settings, tool);
                }
            });
        }
    });
    if choice.is_some() {
        Outcome::Close
    } else {
        Outcome::Keep
    }
}
