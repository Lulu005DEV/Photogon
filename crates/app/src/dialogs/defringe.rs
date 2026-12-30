//! Layer > Matting > Defringe.

use egui::{Context, DragValue};
use photogon_core::doc::MAX_FRINGE;

use super::{Outcome, frame};
use crate::app::PhotogonApp;

pub fn show(app: &mut PhotogonApp, ctx: &Context, width: &mut u32) -> Outcome {
    let choice = frame(ctx, "Defringe", "OK", |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Width");
            let drag = DragValue::new(width).range(1..=MAX_FRINGE).suffix(" px");
            ui.add(drag).labelled_by(label.id);
        });
        ui.weak("Gives the edge of the layer the color just inside it.");
    });
    match choice {
        Some(true) => {
            let targets = app.tab().map(|t| t.targets()).unwrap_or_default();
            let width = *width;
            app.edit_job(ctx, "Defringe", move |doc| {
                targets
                    .iter()
                    .fold(false, |done, &id| doc.defringe(id, width) | done)
            });
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
