//! Rotate Canvas (Arbitrary) and Trim.

use egui::{Context, DragValue};
use photogon_core::transform::{TrimBasis, TrimSides, rotate_image, trim_image};

use super::{Outcome, frame};
use crate::app::PhotogonApp;

pub struct RotateDialog {
    pub degrees: f64,
    pub counter: bool,
}

impl Default for RotateDialog {
    fn default() -> Self {
        Self {
            degrees: 15.0,
            counter: false,
        }
    }
}

pub fn rotate(app: &mut PhotogonApp, ctx: &Context, d: &mut RotateDialog) -> Outcome {
    let choice = frame(ctx, "Rotate Canvas", "OK", |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Angle");
            let field = DragValue::new(&mut d.degrees)
                .range(-360.0..=360.0)
                .suffix("°")
                .clamp_existing_to_range(false)
                .max_decimals(2);
            let field = ui.add(field).labelled_by(label.id);
            crate::widgets::offer_first(ui, &field);
            ui.radio_value(&mut d.counter, false, "°CW")
                .on_hover_text("Clockwise");
            ui.radio_value(&mut d.counter, true, "°CCW")
                .on_hover_text("Counter clockwise");
        });
        ui.weak("The canvas grows to hold the corners.");
    });
    match choice {
        Some(true) => {
            let degrees = if d.counter { -d.degrees } else { d.degrees };
            let fill = app.background;
            let fonts = app.fonts.clone();
            app.edit_job(ctx, "Rotate Canvas", move |doc| {
                rotate_image(doc, degrees, fill, &mut fonts.library())
            });
            if let Some(tab) = app.tab_mut() {
                tab.view.fit_pending = true;
            }
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

pub struct TrimDialog {
    pub basis: TrimBasis,
    pub sides: TrimSides,
}

impl Default for TrimDialog {
    fn default() -> Self {
        Self {
            basis: TrimBasis::Transparent,
            sides: TrimSides::ALL,
        }
    }
}

pub fn trim(app: &mut PhotogonApp, ctx: &Context, d: &mut TrimDialog) -> Outcome {
    let choice = frame(ctx, "Trim", "OK", |ui| {
        ui.label("Trim away");
        ui.radio_value(&mut d.basis, TrimBasis::Transparent, "Transparent pixels");
        ui.radio_value(&mut d.basis, TrimBasis::TopLeft, "Top left pixel color");
        ui.radio_value(
            &mut d.basis,
            TrimBasis::BottomRight,
            "Bottom right pixel color",
        );
        ui.label("From the");
        ui.horizontal(|ui| {
            ui.checkbox(&mut d.sides.top, "Top");
            ui.checkbox(&mut d.sides.bottom, "Bottom");
            ui.checkbox(&mut d.sides.left, "Left");
            ui.checkbox(&mut d.sides.right, "Right");
        });
    });
    match choice {
        Some(true) => {
            let (basis, sides) = (d.basis, d.sides);
            app.edit_job(ctx, "Trim", move |doc| trim_image(doc, basis, sides));
            if let Some(tab) = app.tab_mut() {
                tab.view.fit_pending = true;
            }
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
