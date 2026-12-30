//! The colours of a Gradient Map, edited with the gradient editor.

use egui::Ui;
use photogon_core::color::Rgba8;
use photogon_core::fill::ColorRamp;

use super::gradient_editor;

pub fn show(ui: &mut Ui, dark: &mut Rgba8, light: &mut Rgba8, ramp: &mut Option<ColorRamp>) {
    let id = ui.make_persistent_id("map-stop");
    let mut selected = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0);
    let mut shown = ramp
        .clone()
        .unwrap_or_else(|| ColorRamp::two(*dark, *light));
    if gradient_editor::show_opaque(ui, &mut shown, &mut selected) {
        if let (Some(first), Some(last)) = (shown.stops.first(), shown.stops.last()) {
            // The two end colours stay in step, for files read by 0.1.0.
            (*dark, *light) = (first.color, last.color);
        }
        let plain = shown == ColorRamp::two(*dark, *light);
        *ramp = (!plain).then_some(shown);
    }
    ui.data_mut(|d| d.insert_temp(id, selected));
}
