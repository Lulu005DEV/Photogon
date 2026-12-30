//! Quick Mask Options: what the color lies over, and what it looks like.

use egui::{Context, DragValue};
use photogon_core::cms::QuickMaskLook;

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::color_picker::rgb_box;

/// `before` is the look the dialog opened with; Cancel goes back to it.
pub fn show(app: &mut PhotogonApp, ctx: &Context, before: &mut QuickMaskLook) -> Outcome {
    let look = &mut app.settings.view.quick_mask;
    let choice = frame(ctx, "Quick Mask Options", "OK", |ui| {
        ui.strong("Color Indicates:");
        ui.radio_value(&mut look.selected, false, "Masked Areas");
        ui.radio_value(&mut look.selected, true, "Selected Areas");
        ui.add_space(6.0);
        ui.strong("Color");
        ui.horizontal(|ui| {
            rgb_box(ui, "Quick Mask Color", &mut look.color);
            let label = ui.label("Opacity:");
            let drag = DragValue::new(&mut look.opacity).range(0..=100).suffix("%");
            ui.add(drag).labelled_by(label.id);
        });
        ui.add_space(4.0);
        ui.weak("This changes only how the mask is shown, and what black paints.");
    });
    match choice {
        Some(true) => Outcome::Close,
        Some(false) => {
            *look = *before;
            Outcome::Close
        }
        None => Outcome::Keep,
    }
}
