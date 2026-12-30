//! Assign Profile and Convert to Profile.

use egui::{Context, Ui};
use photogon_core::Document;
use photogon_core::cms::{Intent, Profile, Space, Tone, working};
use photogon_core::mode::ColorMode;

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::color_settings::all_profiles;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Assign,
    Convert,
}

pub struct ProfileDialog {
    kind: Kind,
    /// The kind of color the picture has.
    space: Space,
    /// `None` is "no profile", offered by Assign only.
    entries: Vec<(String, Option<Profile>)>,
    choice: usize,
    intent: Intent,
    current: String,
    error: Option<String>,
}

/// Whether a profile can be chosen.
fn fits(kind: Kind, own: Space, p: &Profile) -> bool {
    match (kind, p.space()) {
        (_, Space::Other) => false,
        (Kind::Assign, space) => space == own,
        _ => true,
    }
}

impl ProfileDialog {
    pub fn new(kind: Kind, doc: &Document) -> Self {
        let space = match doc.info.mode {
            ColorMode::Cmyk => Space::Cmyk,
            ColorMode::Rgb | ColorMode::Indexed(_) => Space::Rgb,
            _ => Space::Gray,
        };
        let ink = space == Space::Cmyk;
        let current = match doc.press_profile() {
            Some(press) if ink => press,
            _ => doc.profile(),
        };
        let mut entries: Vec<(String, Option<Profile>)> = Vec::new();
        if kind == Kind::Assign {
            let plain = match ink {
                true => "Don't color manage (treated as the working CMYK)",
                false => "Don't color manage (treated as sRGB)",
            };
            entries.push((plain.into(), None));
        }
        for l in all_profiles() {
            if fits(kind, space, &l.profile) {
                entries.push((l.name, Some(l.profile)));
            }
        }
        for tone in Tone::ALL.into_iter().skip(1) {
            let p = tone.profile();
            if fits(kind, space, &p) {
                entries.push((tone.label(), Some(p)));
            }
        }
        let mut dialog = Self {
            kind,
            space,
            entries,
            choice: 0,
            intent: working().intent,
            current: current.description(),
            error: None,
        };
        match kind {
            Kind::Assign if doc.info.icc.is_none() => {}
            _ => dialog.select_or_add(current),
        }
        dialog
    }

    fn select_or_add(&mut self, profile: Profile) {
        let same = |e: &(String, Option<Profile>)| e.1.as_ref().is_some_and(|q| q.same(&profile));
        match self.entries.iter().position(same) {
            Some(i) => self.choice = i,
            None => {
                self.entries.push((profile.description(), Some(profile)));
                self.choice = self.entries.len() - 1;
            }
        }
    }

    fn load_file(&mut self, app: &mut PhotogonApp) {
        let Some(path) = app.picker.open_profile(None) else {
            return;
        };
        let loaded = std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|b| Profile::parse(&b).map_err(|e| e.to_string()));
        match loaded {
            Ok(p) if !fits(self.kind, self.space, &p) => {
                self.error = Some("That profile is for another kind of color.".into());
            }
            Ok(p) => {
                self.error = None;
                self.select_or_add(p);
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn body(&mut self, app: &mut PhotogonApp, ui: &mut Ui) {
        ui.label(format!("Current profile: {}", self.current));
        let hint = match self.kind {
            Kind::Assign => {
                "Changes only the label. The numbers stay as they are, so the picture will look different."
            }
            Kind::Convert => {
                "Changes the numbers so the picture looks the same in the new profile. A CMYK or gray profile changes the color mode too."
            }
        };
        ui.weak(hint);
        let selected = self.entries.get(self.choice).map_or("", |e| e.0.as_str());
        crate::widgets::ComboBox::from_label("Profile")
            .selected_text(selected)
            .width(220.0)
            .show_ui(ui, |ui| {
                for (i, (name, _)) in self.entries.iter().enumerate() {
                    ui.selectable_value(&mut self.choice, i, name);
                }
            });
        if ui.button("Load from file…").clicked() {
            self.load_file(app);
        }
        if self.kind != Kind::Assign {
            crate::widgets::ComboBox::from_label("Intent")
                .selected_text(self.intent.label())
                .show_ui(ui, |ui| {
                    for intent in Intent::ALL {
                        ui.selectable_value(&mut self.intent, intent, intent.label());
                    }
                });
        }
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
    }

    fn apply(&self, app: &mut PhotogonApp, ctx: &Context) {
        let profile = self.entries.get(self.choice).and_then(|e| e.1.clone());
        let intent = self.intent;
        match (self.kind, profile) {
            (Kind::Assign, profile) => {
                let result = app
                    .tab_mut()
                    .map(|t| t.edit("Assign Profile", |doc| doc.assign_profile(profile.as_ref())));
                if let Some(Err(e)) = result {
                    app.status = e.to_string();
                }
            }
            (Kind::Convert, Some(target)) => {
                app.edit_job(ctx, "Convert to Profile", move |doc| {
                    doc.convert_profile(&target, intent).is_ok()
                });
            }
            _ => {}
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut ProfileDialog) -> Outcome {
    let title = match dialog.kind {
        Kind::Assign => "Assign Profile",
        Kind::Convert => "Convert to Profile",
    };
    match frame(ctx, title, "OK", |ui| dialog.body(app, ui)) {
        Some(true) => {
            dialog.apply(app, ctx);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
