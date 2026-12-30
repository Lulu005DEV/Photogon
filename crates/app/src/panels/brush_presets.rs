//! Saved brushes: pick one, save the current one, delete, import.

use egui::{ComboBox, TextEdit, Ui};
use photogon_core::paint::preset::BrushPreset;

use crate::app::PhotogonApp;
use crate::files::FileRequest;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let mut chosen = None;
    let label = ui.label("Brush preset");
    ComboBox::from_id_salt("brush-preset")
        .selected_text(if app.brushes.presets.is_empty() {
            "None saved yet"
        } else {
            "Choose…"
        })
        .show_ui(ui, |ui| {
            for (i, p) in app.brushes.presets.iter().enumerate() {
                if ui.selectable_label(false, &p.name).clicked() {
                    chosen = Some(i);
                }
            }
        })
        .response
        .labelled_by(label.id);
    if let Some(preset) = chosen.and_then(|i| app.brushes.presets.get(i).cloned()) {
        app.use_preset(&preset);
        app.status = format!("Brush preset {} chosen.", preset.name);
    }
    ui.horizontal(|ui| {
        let name = ui.label("Preset name");
        ui.add(
            TextEdit::singleline(&mut app.brushes.name)
                .desired_width(110.0)
                .hint_text("Name"),
        )
        .labelled_by(name.id);
    });
    buttons(app, ui);
}

fn buttons(app: &mut PhotogonApp, ui: &mut Ui) {
    let name = app.brushes.name.trim().to_owned();
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(!name.is_empty(), egui::Button::new("Save preset"))
            .on_hover_text("Keeps the brush as it is now, with its pictures")
            .clicked()
        {
            save_current(app, &name);
        }
        let exists = app.brushes.contains(&name);
        if ui
            .add_enabled(exists, egui::Button::new("Delete preset"))
            .clicked()
        {
            app.brushes.remove(&name);
            app.status = format!("Brush preset {name} deleted.");
        }
    });
    if ui
        .button("Import Brushes (.abr)…")
        .on_hover_text("Photoshop brush files, with their settings, textures and folders")
        .clicked()
    {
        app.requests.push(FileRequest::ImportBrushes);
    }
}

fn save_current(app: &mut PhotogonApp, name: &str) {
    let images = app.tools.images.clone();
    let Some(settings) = app.tools.brush_mut().map(|b| *b) else {
        return;
    };
    let preset = BrushPreset {
        name: name.to_owned(),
        folder: String::new(),
        settings,
        images,
        mixing: app.tools.mixing(),
    };
    app.status = match app.brushes.add(preset) {
        Some(problem) => problem,
        None => format!("Brush preset {name} saved."),
    };
}
