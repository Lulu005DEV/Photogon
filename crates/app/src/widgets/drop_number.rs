//! A number to type or drag, with a slider that opens under its arrow, as
//! Opacity and Fill have in the Layers panel.

use std::ops::RangeInclusive;

use egui::{Popup, PopupCloseBehavior, Response, Ui};

use super::Slider;

/// The name, the number and the arrow, in a row. The response tells whether
/// the value changed.
pub fn drop_number(
    ui: &mut Ui,
    name: &str,
    value: &mut f32,
    range: RangeInclusive<f32>,
    suffix: &str,
) -> Response {
    let label = ui.label(name);
    ui.spacing_mut().item_spacing.x = 2.0;
    let number = egui::DragValue::new(value)
        .range(range.clone())
        .suffix(suffix)
        .max_decimals(0);
    // As wide for 5% as for 100%, so that the arrow stays where it is.
    let size = egui::vec2(48.0, ui.spacing().interact_size.y);
    let mut response = ui.add_sized(size, number).labelled_by(label.id);
    let arrow = ui.add(egui::Button::new("⏷").small());
    let title = format!("{name} slider");
    arrow.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &title));
    Popup::menu(&arrow)
        .id(arrow.id.with("slider"))
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.spacing_mut().slider_width = 150.0;
            let slider = Slider::new(value, range).show_value(false);
            response |= ui.add(slider);
        });
    response
}
