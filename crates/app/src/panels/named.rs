//! Names for number fields that a screen reader (and a test) can use. egui
//! takes the unit behind the number for the name otherwise.

use egui::{Response, WidgetInfo};

/// Gives a number field its name, as tooltip and for accessibility.
pub fn number(response: Response, name: &str, value: f64) -> Response {
    let enabled = response.enabled();
    response.widget_info(|| {
        let mut info = WidgetInfo::drag_value(enabled, value);
        info.label = Some(name.to_owned());
        info
    });
    response.on_hover_text(name)
}

/// Gives a drop-down without a label of its own a name.
pub fn combo(response: Response, name: &str) -> Response {
    let enabled = response.enabled();
    response.widget_info(|| WidgetInfo::labeled(egui::Role::ComboBox, enabled, name));
    response.on_hover_text(name)
}
