//! Proof conditions kept under a name.

use egui::Ui;
use photogon_core::cms::{ProofSetup, Space};
use serde::{Deserialize, Serialize};

use super::proof::ProofDialog;
use super::{Method, Pick};
use crate::app::PhotogonApp;
use crate::widgets::ComboBox;

/// A condition kept under a name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedProof {
    pub name: String,
    pub profile: Pick,
    pub method: Method,
    pub black_point: bool,
    pub numbers: bool,
    pub paper: bool,
    pub black_ink: bool,
}

impl SavedProof {
    pub fn setup(&self) -> Option<ProofSetup> {
        let profile = [Space::Cmyk, Space::Rgb]
            .into_iter()
            .find_map(|space| self.profile.read(space))?;
        Some(ProofSetup {
            black_point: self.black_point,
            numbers: self.numbers,
            paper: self.paper,
            black_ink: self.black_ink,
            ..ProofSetup::new(profile, self.method.intent())
        })
    }
}

impl ProofDialog {
    pub(super) fn saved_ones(&mut self, app: &mut PhotogonApp, ui: &mut Ui) {
        let mut gone = None;
        let list = &app.settings.proofs;
        ui.horizontal(|ui| {
            ComboBox::from_label("Condition")
                .selected_text("Custom")
                .width(180.0)
                .show_ui(ui, |ui| {
                    if list.is_empty() {
                        ui.weak("None saved yet");
                    }
                    for (i, saved) in list.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if ui.selectable_label(false, &saved.name).clicked()
                                && let Some(setup) = saved.setup()
                            {
                                (self.setup, self.name) = (setup, saved.name.clone());
                            }
                            if ui.small_button("Delete").clicked() {
                                gone = Some(i);
                            }
                        });
                    }
                });
        });
        if let Some(i) = gone {
            app.settings.proofs.remove(i);
        }
        ui.horizontal(|ui| {
            let label = ui.label("Name");
            ui.text_edit_singleline(&mut self.name)
                .labelled_by(label.id);
            let named = !self.name.trim().is_empty();
            if ui.add_enabled(named, egui::Button::new("Save")).clicked() {
                self.keep(app);
            }
        });
    }

    fn keep(&self, app: &mut PhotogonApp) {
        let s = &self.setup;
        let listed = self.profiles.iter().find(|l| l.profile.same(&s.profile));
        let method = Method::ALL.into_iter().find(|m| m.intent() == s.intent);
        let Some(listed) = listed else {
            return;
        };
        let saved = SavedProof {
            name: self.name.trim().to_owned(),
            profile: listed.from.clone(),
            method: method.unwrap_or_default(),
            black_point: s.black_point,
            numbers: s.numbers,
            paper: s.paper,
            black_ink: s.black_ink,
        };
        let list = &mut app.settings.proofs;
        list.retain(|p| p.name != saved.name);
        list.push(saved);
        app.status = format!("Proof condition \"{}\" saved", self.name.trim());
    }
}
