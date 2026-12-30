//! The kinds of row the pages are made of.

use egui::{ComboBox, DragValue, Ui, emath::Numeric};

use crate::color_picker::rgb_box;

/// A labelled drop-down list.
pub fn choice<T: Copy + PartialEq>(ui: &mut Ui, name: &str, value: &mut T, all: &[(T, &str)]) {
    ui.horizontal(|ui| {
        let label = ui.label(name);
        let shown = all.iter().find(|a| a.0 == *value).map_or("", |a| a.1);
        ComboBox::from_id_salt(name)
            .selected_text(shown)
            .height(420.0)
            .show_ui(ui, |ui| {
                for (v, text) in all {
                    ui.selectable_value(value, *v, *text);
                }
            })
            .response
            .labelled_by(label.id);
    });
}

/// A labelled number. True when it changed.
pub fn number<N: Numeric>(
    ui: &mut Ui,
    name: &str,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    suffix: &str,
) -> bool {
    ui.horizontal(|ui| {
        let label = ui.label(name);
        ui.add(DragValue::new(value).range(range).suffix(suffix))
            .labelled_by(label.id)
            .changed()
    })
    .inner
}

/// A labelled colour box.
pub fn color(ui: &mut Ui, name: &str, value: &mut [u8; 3]) {
    ui.horizontal(|ui| {
        ui.label(name);
        rgb_box(ui, name, value);
    });
}

/// A tick box with a line of explanation under it.
pub fn switch(ui: &mut Ui, value: &mut bool, name: &str, about: &str) {
    ui.checkbox(value, name);
    if !about.is_empty() {
        ui.indent(name, |ui| ui.weak(crate::settings::keys(about)));
    }
}
