//! The settings of the Camera Raw Filter, in sections.

use egui::{CollapsingHeader, Ui};
use photogon_core::filter::fx::{Ctl, Fx};

use crate::widgets::Slider;

/// Sections with the settings in them, by their number in the filter's table.
const SECTIONS: [(&str, &[usize]); 5] = [
    ("Light", &[2, 3, 4, 5, 6, 7]),
    ("Color", &[0, 1, 10, 11]),
    ("Effects", &[8, 9, 15, 14, 20]),
    ("Curve", &[16, 17, 18, 19]),
    ("Detail", &[12, 13]),
];
const COLORS: [&str; 8] = [
    "Reds", "Oranges", "Yellows", "Greens", "Aquas", "Blues", "Purples", "Magentas",
];
/// Where the color mixer's settings begin: three for each color.
const MIXER: usize = 21;

fn slider(ui: &mut Ui, fx: &mut Fx, at: usize, name: &str) {
    let Some(param) = fx.spec().params.get(at) else {
        return;
    };
    if let Ctl::Float(low, high) = param.ctl {
        let decimals = if high - low < 20.0 { 2 } else { 0 };
        let value = &mut fx.values[at];
        ui.add(
            Slider::new(value, low..=high)
                .max_decimals(decimals)
                .text(name),
        );
    }
}

/// Draws the sections; true when something changed.
pub fn controls(ui: &mut Ui, fx: &mut Fx) -> bool {
    let before = *fx;
    ui.horizontal(|ui| {
        let fresh = Fx::new(fx.kind);
        let reset = egui::Button::new("Reset to default");
        if ui.add_enabled(*fx != fresh, reset).clicked() {
            *fx = fresh;
        }
    });
    for (i, (title, settings)) in SECTIONS.iter().enumerate() {
        CollapsingHeader::new(*title)
            .default_open(i < 3)
            .show(ui, |ui| {
                for &at in *settings {
                    let name = fx.spec().params[at].label;
                    slider(ui, fx, at, name.trim_start_matches("Curve "));
                }
            });
    }
    CollapsingHeader::new("Color Mixer").show(ui, |ui| mixer(ui, fx));
    ui.weak("Basic: Photogon's own formulas. There are no profiles, masks or presets.");
    *fx = fx.clamped();
    *fx != before
}

fn mixer(ui: &mut Ui, fx: &mut Fx) {
    let key = ui.scope_id().with("mixer-part");
    let mut part: usize = ui.data(|d| d.get_temp(key)).unwrap_or(0);
    ui.horizontal(|ui| {
        for (i, name) in ["Hue", "Saturation", "Luminance"].iter().enumerate() {
            ui.selectable_value(&mut part, i, *name);
        }
    });
    for (i, name) in COLORS.iter().enumerate() {
        slider(ui, fx, MIXER + 3 * i + part, name);
    }
    ui.data_mut(|d| d.insert_temp(key, part));
}
