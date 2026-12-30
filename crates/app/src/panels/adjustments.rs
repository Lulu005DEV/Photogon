//! The Adjustments panel: a button for each kind of adjustment layer, and a
//! short list of ready-made looks.

use egui::{Ui, vec2};

use crate::app::PhotogonApp;
use crate::commands::Command as C;
use crate::commands::gate;
use crate::icons;
use crate::workspace::layout::PanelId;

/// The kinds, in Photoshop's order.
pub const KINDS: [C; 18] = [
    C::Light,
    C::Levels,
    C::Curves,
    C::Exposure,
    C::ColorAndVibrance,
    C::HueSaturation,
    C::ColorBalance,
    C::BlackWhite,
    C::PhotoFilter,
    C::ChannelMixer,
    C::ColorLookup,
    C::ClarityDehaze,
    C::GrainLayer,
    C::Invert,
    C::Posterize,
    C::Threshold,
    C::GradientMap,
    C::SelectiveColor,
];

const SIDE: f32 = 31.0;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.weak("Add an adjustment");
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        let across = ((ui.available_width() + 3.0) / (SIDE + 3.0))
            .floor()
            .max(1.0);
        for row in KINDS.chunks(across as usize) {
            ui.horizontal(|ui| row.iter().for_each(|&c| button(app, ui, c)));
        }
    });
    ui.add_space(6.0);
    ui.weak("Presets");
    super::look_tiles::show(app, ui);
}

fn button(app: &mut PhotogonApp, ui: &mut Ui, command: C) {
    let name = command.label().trim_end_matches('…');
    let tip = format!("Add a {name} adjustment layer");
    ui.add_enabled_ui(allowed(app, command), |ui| {
        let picture = icons::adjustment(command);
        if icons::prim_button(ui, picture, &tip, false, SIDE).clicked() {
            app.new_adjustment_layer(command);
            app.open_panel(PanelId::Properties);
        }
    });
}

fn allowed(app: &PhotogonApp, command: C) -> bool {
    app.tab().is_some_and(|t| !gate::blocked(command, &t.doc))
}
