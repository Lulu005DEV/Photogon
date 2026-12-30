//! The Rotate View tool's options bar.

use egui::{DragValue, Ui};

use crate::app::PhotogonApp;

pub fn bar(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let mut degrees = tab.view.angle.to_degrees();
    let label = ui.label("View angle");
    let drag = DragValue::new(&mut degrees)
        .range(-180.0..=180.0)
        .suffix("°")
        .max_decimals(1);
    if ui.add(drag).labelled_by(label.id).changed() {
        tab.view.rotate_to(degrees.to_radians());
    }
    let turned = tab.view.angle != 0.0;
    if ui
        .add_enabled(turned, egui::Button::new("Reset View"))
        .clicked()
    {
        tab.view.reset_rotation();
    }
    crate::widgets::hint(
        ui,
        "Drag to turn the view (Shift: 15° steps). Reset before cropping.",
    );
}
