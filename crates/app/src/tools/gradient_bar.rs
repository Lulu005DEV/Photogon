//! The options bar of the Gradient tool.

use egui::{ComboBox, Ui, vec2};

use super::bar::{blend_mode, percent};
use super::gradient::current;
use super::gradient_types;
use crate::app::PhotogonApp;
use crate::panels::gradient_swatch::swatch;
use crate::workspace::layout::PanelId;

const KINDS: [(bool, &str); 2] = [(false, "Gradient"), (true, "Classic Gradient")];

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let classic = app.tools.options.gradient_classic;
    let mut chosen = classic;
    ComboBox::from_id_salt("gradient-kind")
        .selected_text(KINDS[usize::from(classic)].1)
        .show_ui(ui, |ui| {
            for (value, name) in KINDS {
                ui.selectable_value(&mut chosen, value, name);
            }
        })
        .response
        .on_hover_text(
            "Gradient makes a fill layer you can change later. \
             Classic Gradient paints into the layer.",
        );
    if chosen != classic {
        super::gradient::commit(app);
        app.tools.options.gradient_classic = chosen;
    }
    let ramp = current(app).ramp;
    let bar = swatch(ui, &ramp, vec2(84.0, 18.0))
        .on_hover_text("The gradient. Click to change it in the Gradients panel.");
    if bar.clicked() {
        app.open_panel(PanelId::Gradients);
    }
    let o = &mut app.tools.options;
    ui.scope(|ui| gradient_types::buttons(ui, &mut o.gradient_shape));
    blend_mode(ui, &mut o.gradient_blend);
    percent(ui, "Opacity", &mut o.gradient_opacity);
    ui.checkbox(&mut o.gradient_reverse, "Reverse");
    ui.checkbox(&mut o.gradient_dither, "Dither");
    let follows_colors = o.gradient_ramp.is_none();
    ui.add_enabled_ui(follows_colors, |ui| {
        ui.checkbox(&mut o.gradient_fade, "To transparent");
    });
}
