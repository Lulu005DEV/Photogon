//! Small dialogs: Global Light, Scale Effects, Color Decontaminate and the
//! question before purging.

use egui::{Context, DragValue, Ui};

use super::{Outcome, frame};
use crate::app::PhotogonApp;

pub enum TidyingDialog {
    Light { angle: f32, altitude: f32 },
    Scale { percent: f32 },
    Decontaminate { percent: f32 },
    Purge { all: bool },
}

fn number(
    ui: &mut Ui,
    name: &str,
    value: &mut f32,
    most: std::ops::RangeInclusive<f32>,
    end: &str,
) {
    ui.horizontal(|ui| {
        let label = ui.label(name);
        let drag = DragValue::new(value).range(most).suffix(end.to_owned());
        let field = ui.add(drag.max_decimals(0)).labelled_by(label.id);
        crate::widgets::offer_first(ui, &field);
    });
}

impl TidyingDialog {
    fn title(&self) -> &'static str {
        match self {
            Self::Light { .. } => "Global Light",
            Self::Scale { .. } => "Scale Effects",
            Self::Decontaminate { .. } => "Color Decontaminate",
            Self::Purge { all: true } => "Purge All",
            Self::Purge { all: false } => "Purge Histories",
        }
    }

    fn body(&mut self, ui: &mut Ui) {
        match self {
            Self::Light { angle, altitude } => {
                number(ui, "Angle", angle, -180.0..=180.0, "°");
                number(ui, "Altitude", altitude, 0.0..=90.0, "°");
                ui.weak("The light of every effect that uses it.");
            }
            Self::Scale { percent } => {
                number(ui, "Scale", percent, 1.0..=1000.0, "%");
                ui.weak("Sizes and distances of the chosen layers' effects.");
            }
            Self::Decontaminate { percent } => {
                number(ui, "Amount", percent, 0.0..=100.0, "%");
                ui.weak("Soft edges take the color of what lies inside them.");
            }
            Self::Purge { all } => {
                ui.label(if *all {
                    "This empties the clipboard and lets go of every step in the History of all \
                     open pictures."
                } else {
                    "This lets go of every step in the History of all open pictures."
                });
                ui.label("It can't be undone.");
            }
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut TidyingDialog) -> Outcome {
    match frame(ctx, d.title(), "OK", |ui| d.body(ui)) {
        None => return Outcome::Keep,
        Some(false) => return Outcome::Close,
        Some(true) => {}
    }
    let targets = app.tab().map(|t| t.targets()).unwrap_or_default();
    match *d {
        TidyingDialog::Light { angle, altitude } => {
            if let Some(tab) = app.tab_mut() {
                tab.edit("Global Light", |doc| {
                    let light = &mut doc.extras.light;
                    (light.angle, light.altitude) = (angle, altitude);
                });
            }
        }
        TidyingDialog::Scale { percent } => {
            if let Some(tab) = app.tab_mut() {
                tab.edit("Scale Effects", |doc| {
                    for id in targets {
                        if let Some(l) = doc.layer_mut(id) {
                            l.props.effects.scale(percent / 100.0);
                        }
                    }
                });
            }
        }
        TidyingDialog::Decontaminate { percent } => {
            app.edit_job(ctx, "Color Decontaminate", move |doc| {
                let each = targets.into_iter();
                each.fold(false, |done, id| {
                    doc.decontaminate(id, percent / 100.0) | done
                })
            });
        }
        TidyingDialog::Purge { all } => {
            for tab in &mut app.tabs {
                tab.finish_gesture();
                tab.history.purge();
            }
            if all {
                app.purge_clipboard();
            }
            app.status = "Purged.".into();
        }
    }
    Outcome::Close
}
