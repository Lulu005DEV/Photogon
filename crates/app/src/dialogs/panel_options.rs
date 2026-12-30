//! Panel Options, from the menus of the Layers and Info panels.

use egui::{ComboBox, Context, Ui};
use photogon_core::units::Unit;

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::settings::panels::{PanelPrefs, Readout, ThumbSize};

/// Which panel, and the options as they are being changed.
pub enum PanelOptions {
    Layers(PanelPrefs),
    Info(PanelPrefs, Unit),
}

fn layers(ui: &mut Ui, p: &mut PanelPrefs) {
    ui.strong("Thumbnail Size");
    for (size, name) in ThumbSize::ALL {
        ui.radio_value(&mut p.thumbs, size, name);
    }
    ui.add_space(6.0);
    ui.strong("Thumbnail Contents");
    ui.add_enabled_ui(p.thumbs != ThumbSize::None, |ui| {
        ui.radio_value(&mut p.thumbs_layer_bounds, true, "Layer Bounds");
        ui.radio_value(&mut p.thumbs_layer_bounds, false, "Entire Document");
    });
    ui.add_space(6.0);
    ui.checkbox(&mut p.expand_new_effects, "Expand New Effects");
    ui.checkbox(&mut p.ask_before_bin, "Ask Before the Bin Deletes a Layer");
}

fn choice<T: Copy + PartialEq>(ui: &mut Ui, name: &str, value: &mut T, all: &[(T, &str)]) {
    ui.horizontal(|ui| {
        let label = ui.label(name);
        let shown = all.iter().find(|a| a.0 == *value).map_or("", |a| a.1);
        ComboBox::from_id_salt(name)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (v, text) in all {
                    ui.selectable_value(value, *v, *text);
                }
            })
            .response
            .labelled_by(label.id);
    });
}

fn info(ui: &mut Ui, p: &mut PanelPrefs, unit: &mut Unit) {
    choice(ui, "First Color Readout", &mut p.info[0], &Readout::ALL);
    choice(ui, "Second Color Readout", &mut p.info[1], &Readout::ALL);
    let units = Unit::ALL.map(|u| (u, u.label()));
    choice(ui, "Mouse Coordinates", unit, &units);
    ui.weak("The coordinates use the same units as the rulers.");
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut PanelOptions) -> Outcome {
    let title = match d {
        PanelOptions::Layers(_) => "Layers Panel Options",
        PanelOptions::Info(..) => "Info Panel Options",
    };
    let choice = frame(ctx, title, "OK", |ui| match d {
        PanelOptions::Layers(p) => layers(ui, p),
        PanelOptions::Info(p, unit) => info(ui, p, unit),
    });
    match choice {
        Some(true) => {
            match d {
                PanelOptions::Layers(p) => app.settings.panels = p.clone(),
                PanelOptions::Info(p, unit) => {
                    app.settings.panels = p.clone();
                    app.settings.guides.ruler_unit = *unit;
                }
            }
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
