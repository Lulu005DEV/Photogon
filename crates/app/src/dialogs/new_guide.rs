//! View > New Guide: a guide at a position you type.

use egui::{Context, DragValue, RadioButton};
use photogon_core::doc::{Guide, Orientation};
use photogon_core::units::Unit;

use super::{Outcome, frame};
use crate::app::PhotogonApp;

pub struct NewGuideDialog {
    pub orientation: Orientation,
    /// Where, in `unit`.
    pub position: f64,
    pub unit: Unit,
}

impl NewGuideDialog {
    /// Starts in the ruler's unit, at the middle of the picture.
    pub fn for_app(app: &PhotogonApp) -> Self {
        let unit = app.settings.guides.ruler_unit;
        let (w, dpi) = app.tab().map_or((0.0, 72.0), |t| {
            (f64::from(t.doc.width), f64::from(t.doc.info.dpi))
        });
        Self {
            orientation: Orientation::Vertical,
            position: (w / 2.0 * unit.per_pixel(dpi) * 1000.0).round() / 1000.0,
            unit,
        }
    }

    /// The guide this dialog describes, for a picture at `dpi`.
    pub fn guide(&self, dpi: f64) -> Guide {
        let at = (self.position / self.unit.per_pixel(dpi)) as f32;
        Guide {
            orientation: self.orientation,
            at,
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut NewGuideDialog) -> Outcome {
    let choice = frame(ctx, "New Guide", "OK", |ui| {
        ui.horizontal(|ui| {
            ui.label("Orientation");
            for (name, o) in [
                ("Horizontal", Orientation::Horizontal),
                ("Vertical", Orientation::Vertical),
            ] {
                if ui.add(RadioButton::new(d.orientation == o, name)).clicked() {
                    d.orientation = o;
                }
            }
        });
        ui.horizontal(|ui| {
            let label = ui.label("Position");
            let field = DragValue::new(&mut d.position)
                .suffix(format!(" {}", d.unit.short()))
                .max_decimals(3);
            let field = ui.add(field).labelled_by(label.id);
            crate::widgets::offer_first(ui, &field);
        });
    });
    match choice {
        Some(true) => {
            let dpi = app.tab().map_or(72.0, |t| f64::from(t.doc.info.dpi));
            let guide = d.guide(dpi);
            app.settings.guides.show_guides = true;
            app.settings.guides.extras = true;
            if let Some(tab) = app.tab_mut() {
                tab.edit("New Guide", |doc| doc.extras.marks.add_guide(guide));
            }
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
