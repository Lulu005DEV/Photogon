//! Asked when a picture's profile is missing or not the working one.

use egui::{Context, Ui};
use photogon_core::cms::{Profile, Space};

use super::policy::{Asked, convert, drop_profile, embedded, kind};
use super::{Listed, all_profiles};
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, Outcome, frame_sized};
use crate::widgets::ComboBox;

pub struct ProfileQuestion {
    tab: u64,
    name: String,
    asked: Asked,
    own: String,
    working: Profile,
    choice: usize,
    /// For Assign Profile, when there is none.
    others: Vec<Listed>,
    other: usize,
}

impl ProfileQuestion {
    pub fn new(app: &PhotogonApp, tab: u64, asked: Asked) -> Option<Self> {
        let tab = app.tabs.iter().find(|t| t.id == tab)?;
        let (_, working) = kind(&tab.doc)?;
        let own = embedded(&tab.doc).map_or_else(String::new, |p| p.description());
        let fits = |l: &Listed| match working.space() {
            Space::Cmyk => l.profile.space() == Space::Cmyk,
            _ => matches!(l.profile.space(), Space::Rgb | Space::Gray),
        };
        Some(Self {
            tab: tab.id,
            name: tab.name.clone(),
            asked,
            own,
            choice: usize::from(asked == Asked::Missing),
            others: all_profiles().into_iter().filter(fits).collect(),
            working,
            other: 0,
        })
    }

    fn body(&mut self, ui: &mut Ui) {
        let working = self.working.description();
        match self.asked {
            Asked::Mismatch => {
                ui.label(format!(
                    "\"{}\" has a color profile that is not the working space.",
                    self.name
                ));
                ui.weak(format!("Embedded: {}\nWorking: {working}", self.own));
                ui.add_space(6.0);
                let ways = [
                    "Use the embedded profile (instead of the working space)",
                    "Convert the colors to the working space",
                    "Discard the embedded profile (don't color manage)",
                ];
                for (i, way) in ways.into_iter().enumerate() {
                    ui.radio_value(&mut self.choice, i, way);
                }
            }
            Asked::Missing => {
                ui.label(format!("\"{}\" has no color profile.", self.name));
                ui.add_space(6.0);
                ui.radio_value(&mut self.choice, 0, "Leave as is (don't color manage)");
                let assign = format!("Assign the working space: {working}");
                ui.radio_value(&mut self.choice, 1, assign);
                ui.radio_value(&mut self.choice, 2, "Assign another profile:");
                let shown = self.others.get(self.other).map_or("", |l| l.name.as_str());
                ui.add_enabled_ui(self.choice == 2, |ui| {
                    ComboBox::from_label("Profile")
                        .selected_text(shown)
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            for (i, l) in self.others.iter().enumerate() {
                                ui.selectable_value(&mut self.other, i, &l.name);
                            }
                        });
                });
            }
        }
    }

    fn apply(&self, app: &mut PhotogonApp) {
        let intent = app.settings.color.method.intent();
        let Some(tab) = app.tabs.iter_mut().find(|t| t.id == self.tab) else {
            return;
        };
        match (self.asked, self.choice) {
            (Asked::Mismatch, 1) => {
                tab.edit("Convert to Profile", |doc| {
                    convert(doc, &self.working, intent);
                });
            }
            (Asked::Mismatch, 2) => tab.edit("Assign Profile", drop_profile),
            (Asked::Missing, 1 | 2) => {
                let profile = match self.choice {
                    1 => Some(&self.working),
                    _ => self.others.get(self.other).map(|l| &l.profile),
                };
                // Without a profile a picture is sRGB already.
                if profile.is_some_and(|p| !p.is_srgb()) {
                    let done = tab.edit("Assign Profile", |doc| doc.assign_profile(profile));
                    if let Err(e) = done {
                        app.status = e.to_string();
                    }
                }
            }
            _ => {}
        }
    }
}

impl PhotogonApp {
    /// Brings up the next question about an opened picture.
    pub fn ask_about_profiles(&mut self) {
        while !self.profile_queue.is_empty() {
            let (tab, asked) = self.profile_queue.remove(0);
            if let Some(q) = ProfileQuestion::new(self, tab, asked) {
                self.dialog = Some(Dialog::ProfileQuestion(Box::new(q)));
                return;
            }
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, question: &mut ProfileQuestion) -> Outcome {
    let title = match question.asked {
        Asked::Mismatch => "Embedded Profile Mismatch",
        Asked::Missing => "Missing Profile",
    };
    match frame_sized(ctx, title, "OK", 420.0, |ui| question.body(ui)) {
        Some(true) => {
            question.apply(app);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
