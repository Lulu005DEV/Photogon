//! The Gradients panel: the current gradient with its editor, and presets.

use egui::{Button, TextEdit, Ui, vec2};
use photogon_core::fill::ColorRamp;
use photogon_core::fill::library::{self, NamedRamp};

use super::gradient_editor;
use super::gradient_swatch::swatch;
use crate::app::PhotogonApp;
use crate::tools::gradient::{current, set_ramp};

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Foreground to Background")
            .on_hover_text("Follows the two colors as they change")
            .clicked()
        {
            app.tools.options.gradient_ramp = None;
            app.tools.options.gradient_fade = false;
        }
        if ui.button("Foreground to Transparent").clicked() {
            app.tools.options.gradient_ramp = None;
            app.tools.options.gradient_fade = true;
        }
    });
    // Editing works on the gradient as it looks now; any change makes it a
    // fixed gradient of its own.
    let mut ramp = current(app).ramp;
    let mut selected = app.gradients.selected;
    let changed = gradient_editor::show(ui, &mut ramp, &mut selected);
    app.gradients.selected = selected;
    if changed {
        set_ramp(app, ramp);
    }
    presets(app, ui);
    keeping(app, ui);
}

fn presets(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.label("Presets");
    let all: Vec<NamedRamp> = library::builtin()
        .into_iter()
        .chain(app.gradients.saved.clone())
        .collect();
    let mut picked: Option<ColorRamp> = None;
    ui.horizontal_wrapped(|ui| {
        for named in &all {
            let tip = named.name.clone();
            if swatch(ui, &named.ramp, vec2(44.0, 16.0))
                .on_hover_text(tip)
                .clicked()
            {
                picked = Some(named.ramp.clone());
            }
        }
    });
    if let Some(ramp) = picked {
        set_ramp(app, ramp);
        app.gradients.selected = 0;
    }
}

fn keeping(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        let label = ui.label("Gradient name");
        ui.add(
            TextEdit::singleline(&mut app.gradients.name)
                .desired_width(100.0)
                .hint_text("Name"),
        )
        .labelled_by(label.id);
    });
    let name = app.gradients.name.trim().to_owned();
    ui.horizontal(|ui| {
        if ui
            .add_enabled(!name.is_empty(), Button::new("Save gradient"))
            .clicked()
        {
            let named = NamedRamp {
                name: name.clone(),
                ramp: current(app).ramp,
            };
            app.status = match app.gradients.add(named) {
                Some(problem) => problem,
                None => format!("Gradient {name} saved."),
            };
        }
        if ui
            .add_enabled(
                app.gradients.is_saved(&name),
                Button::new("Delete gradient"),
            )
            .clicked()
        {
            app.gradients.remove(&name);
            app.status = format!("Gradient {name} deleted.");
        }
    });
}
