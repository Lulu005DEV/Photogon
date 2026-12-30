//! Edit > Stroke…, as in Photoshop: a line along the selection's edge.

use egui::{Context, DragValue};
use photogon_core::Rgba8;
use photogon_core::blend::BlendMode;
use photogon_core::select::fill_with::{Location, Style, stroke};

use super::fill::blending;
use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::color_picker::color_box;

pub struct StrokeDialog {
    pub width: f32,
    pub colour: Rgba8,
    pub location: Location,
    pub mode: BlendMode,
    pub percent: f32,
    pub preserve: bool,
}

impl StrokeDialog {
    /// Starts with the foreground colour.
    pub fn new(colour: Rgba8) -> Self {
        Self {
            width: 1.0,
            colour,
            location: Location::Center,
            mode: BlendMode::Normal,
            percent: 100.0,
            preserve: false,
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut StrokeDialog) -> Outcome {
    let choice = frame(ctx, "Stroke", "OK", |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Width");
            let drag = DragValue::new(&mut d.width)
                .range(1.0..=250.0)
                .suffix(" px")
                .max_decimals(0);
            ui.add(drag).labelled_by(label.id);
        });
        ui.horizontal(|ui| {
            ui.label("Color");
            color_box(ui, "Stroke color", &mut d.colour);
        });
        ui.horizontal(|ui| {
            ui.label("Location");
            for (place, name) in [
                (Location::Inside, "Inside"),
                (Location::Center, "Center"),
                (Location::Outside, "Outside"),
            ] {
                ui.radio_value(&mut d.location, place, name);
            }
        });
        ui.add_space(6.0);
        blending(ui, "stroke-mode", &mut d.mode, &mut d.percent);
        ui.checkbox(&mut d.preserve, "Preserve Transparency");
    });
    match choice {
        Some(true) => {
            run(app, d);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn run(app: &mut PhotogonApp, d: &StrokeDialog) {
    let style = Style {
        mode: d.mode,
        opacity: d.percent / 100.0,
        preserve: d.preserve,
    };
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let Some(id) = tab.doc.active else {
        return;
    };
    let (colour, width, location) = (d.colour, d.width, d.location);
    if !tab.edit("Stroke", |doc| {
        stroke(doc, id, colour, width, location, style)
    }) {
        app.status = "Stroke needs a selection and a visible pixel layer.".into();
    }
}
