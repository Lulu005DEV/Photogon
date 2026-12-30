//! Offering recovered documents after a crash.

use egui::{Context, Id, Modal};

use super::Outcome;
use crate::app::PhotogonApp;
use crate::recovery::{Recovered, remove};

/// Esc or clicking away keeps the files, so they are offered again next time.
pub fn show_recovered(app: &mut PhotogonApp, ctx: &Context, found: &[Recovered]) -> Outcome {
    let mut outcome = Outcome::Keep;
    let modal = Modal::new(Id::unique("recover")).show(ctx, |ui| {
        ui.set_width(420.0);
        ui.heading("Recover unsaved work?");
        ui.label(
            "Photogon did not close properly last time. These documents were saved automatically:",
        );
        ui.add_space(6.0);
        for item in found {
            ui.label(format!("• {}", item.name));
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button("Open them").clicked() {
                found.iter().for_each(|f| app.restore(ctx, f.clone()));
                outcome = Outcome::Close;
            }
            if ui.button("Discard them").clicked() {
                found.iter().for_each(|f| remove(&f.file));
                outcome = Outcome::Close;
            }
            if ui.button("Ask me later").clicked() {
                outcome = Outcome::Close;
            }
        });
    });
    if super::frame::given_up(&modal) {
        outcome = Outcome::Close;
    }
    outcome
}
