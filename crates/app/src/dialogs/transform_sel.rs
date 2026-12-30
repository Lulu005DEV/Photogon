//! Transform Selection, as numbers: scale, rotate and move the outline of
//! the selection about its centre. (There are no on-canvas handles.)

use egui::{Context, DragValue, Ui};
use photogon_core::select;

use super::{Outcome, frame};
use crate::app::PhotogonApp;

pub struct TransformSelDialog {
    pub width: f64,
    pub height: f64,
    pub link: bool,
    pub degrees: f64,
    pub dx: f64,
    pub dy: f64,
}

impl Default for TransformSelDialog {
    fn default() -> Self {
        Self {
            width: 100.0,
            height: 100.0,
            link: true,
            degrees: 0.0,
            dx: 0.0,
            dy: 0.0,
        }
    }
}

fn number(
    ui: &mut Ui,
    label: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    unit: &str,
) -> bool {
    let text = ui.label(label);
    ui.add(
        DragValue::new(value)
            .range(range)
            .suffix(unit)
            .max_decimals(2),
    )
    .labelled_by(text.id)
    .changed()
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut TransformSelDialog) -> Outcome {
    let choice = frame(ctx, "Transform Selection", "OK", |ui| {
        ui.horizontal(|ui| {
            let old = d.width;
            if number(ui, "Width", &mut d.width, 1.0..=2000.0, "%") && d.link && old > 0.0 {
                d.height = d.width;
            }
            let old = d.height;
            if number(ui, "Height", &mut d.height, 1.0..=2000.0, "%") && d.link && old > 0.0 {
                d.width = d.height;
            }
            ui.checkbox(&mut d.link, "Link");
        });
        ui.horizontal(|ui| {
            number(ui, "Rotate", &mut d.degrees, -360.0..=360.0, "°");
        });
        ui.horizontal(|ui| {
            number(ui, "Move X", &mut d.dx, -30000.0..=30000.0, " px");
            number(ui, "Move Y", &mut d.dy, -30000.0..=30000.0, " px");
        });
        ui.weak("The outline is moved, not the pixels. Edges are resampled.");
    });
    match choice {
        Some(true) => {
            let (scale, degrees, offset) = ((d.width, d.height), d.degrees, (d.dx, d.dy));
            if let Some(tab) = app.tab_mut() {
                let Some(map) = select::about_centre(&tab.doc, scale, degrees, offset) else {
                    return Outcome::Close;
                };
                tab.edit("Transform Selection", |doc| {
                    select::transform_selection(doc, map)
                });
            }
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
