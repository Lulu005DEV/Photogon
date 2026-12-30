//! Small controls shared by the brush panels.

use crate::widgets::Slider;
use egui::{ComboBox, Ui};

/// A number on a slider with a label.
pub fn slider(ui: &mut Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    let text = ui.label(label);
    ui.add(Slider::new(value, range).max_decimals(1))
        .labelled_by(text.id);
}

/// A 0 to 1 value shown as a percentage on a slider.
pub fn percent(ui: &mut Ui, label: &str, value: &mut f32) {
    let text = ui.label(label);
    ui.add(Slider::new(value, 0.0..=1.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)))
        .labelled_by(text.id);
}

/// A drop-down list for one of a few values.
pub fn pick<T: PartialEq + Copy>(ui: &mut Ui, label: &str, value: &mut T, options: &[(T, &str)]) {
    let text = ui.label(label);
    let shown = options
        .iter()
        .find(|o| o.0 == *value)
        .map_or("", |o| o.1)
        .to_owned();
    ComboBox::from_id_salt(("brush-pick", label))
        .selected_text(shown)
        .height(420.0)
        .show_ui(ui, |ui| {
            for (v, name) in options {
                ui.selectable_value(value, *v, *name);
            }
        })
        .response
        .labelled_by(text.id);
}
