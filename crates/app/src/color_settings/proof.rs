//! View > Proof Setup: ready conditions, and a window to make your own.

use egui::{Context, Ui};
use photogon_core::cms::{Eyes, Intent, Profile, ProofSetup, Shows, Space, default_proof};
use photogon_core::mode::ColorMode;

use super::{Listed, Method, Pick, SavedProof, all_profiles};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::dialogs::{Dialog, Outcome, frame_sized};
use crate::session::Tab;
use crate::widgets::ComboBox;

/// What the entries of the Proof Setup menu stand for.
pub fn ready(command: Command) -> Option<ProofSetup> {
    use Command as C;
    let usual = default_proof();
    let shows = |shows| ProofSetup {
        shows,
        ..default_proof()
    };
    let eyes = |eyes| ProofSetup {
        eyes: Some(eyes),
        ..default_proof()
    };
    Some(match command {
        C::ProofPress => usual,
        C::ProofCyan => shows(Shows::Plate(0)),
        C::ProofMagenta => shows(Shows::Plate(1)),
        C::ProofYellow => shows(Shows::Plate(2)),
        C::ProofBlack => shows(Shows::Plate(3)),
        C::ProofCmy => shows(Shows::WithoutBlack),
        C::ProofScreen => ProofSetup::new(Profile::srgb(), Intent::RelativeColorimetric),
        C::ProofProtanopia => eyes(Eyes::Protanopia),
        C::ProofDeuteranopia => eyes(Eyes::Deuteranopia),
        _ => return None,
    })
}

/// Whether a window proofs with this one now.
pub fn is_now(tab: &Tab, setup: &ProofSetup) -> bool {
    let mut now = tab.proof.proof.clone();
    if now.profile.same(&setup.profile) {
        now.profile = setup.profile.clone();
    }
    now == *setup
}

pub struct ProofDialog {
    pub(super) setup: ProofSetup,
    /// What was set before, for Cancel.
    pub(super) before: (ProofSetup, bool),
    pub(super) profiles: Vec<Listed>,
    pub(super) name: String,
    pub(super) preview: bool,
}

impl ProofDialog {
    pub fn new(tab: &Tab) -> Self {
        let mut setup = tab.proof.proof.clone();
        (setup.shows, setup.eyes) = (Shows::Everything, None);
        let mut profiles = all_profiles();
        profiles.retain(|l| matches!(l.profile.space(), Space::Cmyk | Space::Rgb));
        if !profiles.iter().any(|l| l.profile.same(&setup.profile)) {
            profiles.push(Listed {
                name: setup.profile.description(),
                profile: setup.profile.clone(),
                from: Pick::BuiltIn(setup.profile.description()),
            });
        }
        Self {
            before: (tab.proof.proof.clone(), tab.proof.proof_colours),
            setup,
            profiles,
            name: String::new(),
            preview: true,
        }
    }

    fn body(&mut self, app: &mut PhotogonApp, ui: &mut Ui) {
        self.saved_ones(app, ui);
        ui.separator();
        let ink = app
            .tab()
            .is_some_and(|t| t.doc.info.mode == ColorMode::Cmyk);
        let s = &mut self.setup;
        let shown = s.profile.description();
        ComboBox::from_label("Device to Simulate")
            .selected_text(shown)
            .width(240.0)
            .show_ui(ui, |ui| {
                for l in &self.profiles {
                    let here = l.profile.same(&s.profile);
                    if ui.selectable_label(here, &l.name).clicked() {
                        s.profile = l.profile.clone();
                    }
                }
            });
        let press = s.profile.space() == Space::Cmyk;
        ui.add_enabled(
            ink && press,
            egui::Checkbox::new(&mut s.numbers, "Preserve CMYK Numbers"),
        )
        .on_disabled_hover_text("Only for a CMYK picture on a press")
        .on_hover_text("Shows the inks as they are on that press, without converting them");
        let converts = !(s.numbers && ink && press);
        ui.add_enabled_ui(converts, |ui| {
            ComboBox::from_label("Rendering Intent")
                .selected_text(s.intent.label())
                .width(180.0)
                .show_ui(ui, |ui| {
                    for m in Method::ALL {
                        ui.selectable_value(&mut s.intent, m.intent(), m.intent().label());
                    }
                });
            ui.checkbox(&mut s.black_point, "Black Point Compensation");
        });
        ui.add_space(4.0);
        ui.strong("Display Options (On-Screen)");
        ui.add_enabled_ui(press, |ui| {
            ui.checkbox(&mut s.paper, "Simulate Paper Color");
            let mut black = s.black_ink || s.paper;
            ui.add_enabled_ui(!s.paper, |ui| {
                if ui.checkbox(&mut black, "Simulate Black Ink").changed() {
                    s.black_ink = black;
                }
            });
        });
        ui.checkbox(&mut self.preview, "Preview");
        ui.weak("The screen is assumed to be sRGB.");
    }

    fn put(&self, app: &mut PhotogonApp, (setup, on): (ProofSetup, bool)) {
        if let Some(tab) = app.tab_mut() {
            (tab.proof.proof, tab.proof.proof_colours) = (setup, on);
        }
    }
}

impl PhotogonApp {
    /// One of the entries of the Proof Setup menu.
    pub(crate) fn run_proof_command(&mut self, command: Command) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        if command == Command::ProofSetup {
            let dialog = ProofDialog::new(tab);
            self.dialog = Some(Dialog::Proof(Box::new(dialog)));
            return;
        }
        if let Some(setup) = ready(command) {
            (tab.proof.proof, tab.proof.proof_colours) = (setup, true);
            self.status = format!("Proof colors on: {}", command.label());
        }
    }

    /// One that was saved.
    pub(crate) fn proof_with(&mut self, saved: &SavedProof) {
        match saved.setup() {
            Some(setup) => {
                if let Some(tab) = self.tab_mut() {
                    (tab.proof.proof, tab.proof.proof_colours) = (setup, true);
                }
            }
            None => self.notice("The profile of that proof condition cannot be read any more."),
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut ProofDialog) -> Outcome {
    let title = "Customize Proof Condition";
    let done = frame_sized(ctx, title, "OK", 380.0, |ui| dialog.body(app, ui));
    let now = (dialog.setup.clone(), true);
    match done {
        Some(true) => {
            dialog.put(app, now);
            Outcome::Close
        }
        Some(false) => {
            dialog.put(app, dialog.before.clone());
            Outcome::Close
        }
        None => {
            let shown = if dialog.preview {
                now
            } else {
                dialog.before.clone()
            };
            dialog.put(app, shown);
            Outcome::Keep
        }
    }
}
