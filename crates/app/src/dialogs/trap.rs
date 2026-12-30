//! Image > Trap: how far inks go under each other.

use egui::{Context, DragValue, Ui};
use photogon_core::filter::trap::{WIDEST, trap};

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::widgets::ComboBox;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    Pixels,
    Points,
    Millimeters,
}

impl Unit {
    const ALL: [(Self, &'static str); 3] = [
        (Self::Pixels, "Pixels"),
        (Self::Points, "Points"),
        (Self::Millimeters, "Millimeters"),
    ];

    fn pixels(self, dpi: f32) -> f32 {
        match self {
            Self::Pixels => 1.0,
            Self::Points => dpi / 72.0,
            Self::Millimeters => dpi / 25.4,
        }
    }
}

pub struct TrapDialog {
    width: f32,
    unit: Unit,
}

impl Default for TrapDialog {
    fn default() -> Self {
        Self {
            width: 1.0,
            unit: Unit::Pixels,
        }
    }
}

impl TrapDialog {
    fn pixels(&self, dpi: f32) -> u32 {
        let px = (self.width * self.unit.pixels(dpi)).round();
        (px.max(1.0) as u32).min(WIDEST)
    }

    fn body(&mut self, ui: &mut Ui, dpi: f32) {
        ui.horizontal(|ui| {
            let label = ui.label("Width");
            let value = DragValue::new(&mut self.width)
                .range(0.01..=99.0)
                .speed(0.05);
            ui.add(value).labelled_by(label.id);
            let shown = Unit::ALL
                .iter()
                .find(|u| u.0 == self.unit)
                .map_or("", |u| u.1);
            ui.push_id("trap", |ui| {
                ComboBox::from_label("in")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for (unit, name) in Unit::ALL {
                            ui.selectable_value(&mut self.unit, unit, name);
                        }
                    });
            });
        });
        let px = self.pixels(dpi);
        ui.weak(format!(
            "That is {px} pixel{} here, of at most {WIDEST}. Lighter inks spread under darker \
             ones on the chosen layer; flatten a layered picture first.",
            if px == 1 { "" } else { "s" }
        ));
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut TrapDialog) -> Outcome {
    let Some((dpi, layer)) = app.tab().map(|t| (t.doc.info.dpi, t.doc.active)) else {
        return Outcome::Close;
    };
    match frame(ctx, "Trap", "OK", |ui| dialog.body(ui, dpi)) {
        Some(true) => {
            let width = dialog.pixels(dpi);
            if let Some(id) = layer {
                app.edit_job(ctx, "Trap", move |doc| trap(doc, id, width));
            }
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
