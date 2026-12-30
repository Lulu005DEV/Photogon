//! Menu entries with a tick beside them while they are on.

use egui::{Button, Response, Stroke, Ui, pos2};

/// Room at the left of every entry of a menu for the ticks. Call it first in
/// a menu that has any, so that all its entries line up.
pub fn gutter(ui: &mut Ui) {
    ui.spacing_mut().button_padding.x = 22.0;
}

/// Adds a button and ticks it if `on`.
pub fn ticked(ui: &mut Ui, enabled: bool, on: bool, name: &str, button: Button<'_>) -> Response {
    let response = ui.add_enabled(enabled, button);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, name));
    if on {
        let x = response.rect.left() + 7.0;
        let y = response.rect.center().y;
        let color = if enabled {
            crate::theme::accent()
        } else {
            crate::theme::text_dim()
        };
        let points = vec![
            pos2(x, y + 0.5),
            pos2(x + 3.5, y + 4.0),
            pos2(x + 9.0, y - 4.0),
        ];
        ui.painter().line(points, Stroke::new(1.8, color));
    }
    response
}
