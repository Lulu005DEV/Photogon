//! Small controls the style window shares: colours, sliders, blend modes,
//! contours and gradients.
//!
//! Their sliders clamp edits only. By default egui rounds a slider's value to
//! the decimals it shows on every frame, which would alter a layer just by
//! looking at it.

use crate::widgets::Slider;
use egui::{ComboBox, Ui};
use photogon_core::color::Rgba8;
use photogon_core::doc::{CONTOUR_PRESETS, Contour};
use photogon_core::fill::GradientFill;
use photogon_core::paint::gradient::GradientShape;

use crate::color_picker::color_box;
use crate::panels::gradient_editor;

pub fn color(ui: &mut Ui, label: &str, value: &mut Rgba8) {
    ui.horizontal(|ui| {
        ui.label(label);
        color_box(ui, label, value);
    });
}

/// A 0 to 1 amount shown as a percentage.
pub fn percent(ui: &mut Ui, label: &str, value: &mut f32) {
    let mut shown = (*value * 100.0).round();
    let slider = Slider::new(&mut shown, 0.0..=100.0)
        .clamping(egui::SliderClamping::Edits)
        .fixed_decimals(0)
        .text(label);
    // Only a real change writes back, so rounding never counts as an edit.
    if ui.add(slider).changed() {
        *value = shown / 100.0;
    }
}

pub fn angle(ui: &mut Ui, label: &str, value: &mut f32) {
    ui.add(
        Slider::new(value, -180.0..=180.0)
            .clamping(egui::SliderClamping::Edits)
            .max_decimals(0)
            .text(label),
    );
}

/// The named contours; "Custom" for one that came from a file.
pub fn contour_menu(ui: &mut Ui, label: &str, value: &mut Contour) -> egui::Response {
    let name = value
        .preset_index()
        .map_or("Custom", |i| CONTOUR_PRESETS[i]);
    ComboBox::from_id_salt(("contour", label))
        .selected_text(name)
        .width(110.0)
        .show_ui(ui, |ui| {
            for (i, preset) in CONTOUR_PRESETS.iter().enumerate() {
                let picked = value.preset_index() == Some(i);
                if ui.selectable_label(picked, *preset).clicked() {
                    *value = Contour::preset(i);
                }
            }
        })
        .response
}

/// The ramp with its stops, Method and Smoothness.
fn ramp(ui: &mut Ui, label: &str, g: &mut GradientFill) {
    let key = ui.scope_id().with(("chosen-stop", label));
    let mut chosen: usize = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    ui.push_id(label, |ui| {
        gradient_editor::show(ui, &mut g.ramp, &mut chosen);
    });
    ui.data_mut(|d| d.insert_temp(key, chosen));
}

pub fn gradient(ui: &mut Ui, label: &str, g: &mut GradientFill) {
    ui.label(label);
    ramp(ui, label, g);
    ui.horizontal(|ui| {
        let text = ui.label("Style");
        ComboBox::from_id_salt(("gshape", label))
            .selected_text(
                GradientShape::ALL
                    .iter()
                    .find(|s| s.0 == g.shape)
                    .map_or("", |s| s.1),
            )
            .show_ui(ui, |ui| {
                for (shape, name) in GradientShape::ALL {
                    ui.selectable_value(&mut g.shape, shape, name);
                }
            })
            .response
            .labelled_by(text.id);
    });
    angle(ui, "Gradient angle", &mut g.angle);
    ui.add(
        Slider::new(&mut g.scale, 10.0..=150.0)
            .max_decimals(0)
            // A gradient dragged on the canvas may be shorter or longer.
            .clamping(egui::SliderClamping::Never)
            .text("Gradient scale"),
    );
    ui.checkbox(&mut g.reverse, "Reverse");
    ui.checkbox(&mut g.dither, "Dither");
}
