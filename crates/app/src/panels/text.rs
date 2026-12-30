//! The text controls of the options bar and Properties, each put together
//! from the fields in `type_fields`.

use egui::Ui;
use photogon_core::doc::TextSpec;

use super::type_fields::{Measure, alignment, font, smoothing};
use crate::fonts::Fonts;

/// Edits `spec` on one line, for the options bar.
pub fn controls(ui: &mut Ui, id: &str, spec: &mut TextSpec, fonts: &Fonts, m: Measure) {
    font(ui, id, spec, fonts);
    size(ui, id, spec, m);
    smoothing(ui, id, &mut spec.anti_alias);
    ui.separator();
    alignment(ui, &mut spec.align);
    ui.separator();
}

/// The least that sets text, for the Contextual Task Bar.
pub fn compact(ui: &mut Ui, id: &str, spec: &mut TextSpec, fonts: &Fonts, m: Measure) {
    font(ui, id, spec, fonts);
    size(ui, id, spec, m);
    alignment(ui, &mut spec.align);
}

/// The size, which text that sizes itself keeps to itself.
fn size(ui: &mut Ui, id: &str, spec: &mut TextSpec, m: Measure) {
    let own = spec.sizes_itself();
    let area = ui.add_enabled_ui(!own, |ui| m.size(ui, id, &mut spec.size));
    if own {
        area.response
            .on_hover_text("The text sizes itself to fill its line or its box");
    }
}

/// The most used controls on short rows, for Properties.
pub fn stacked(ui: &mut Ui, id: &str, spec: &mut TextSpec, fonts: &Fonts, m: Measure) {
    ui.horizontal_wrapped(|ui| font(ui, id, spec, fonts));
    ui.horizontal(|ui| {
        size(ui, id, spec, m);
        alignment(ui, &mut spec.align);
    });
    ui.horizontal(|ui| smoothing(ui, id, &mut spec.anti_alias));
}
