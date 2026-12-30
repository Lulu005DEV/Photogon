//! The Color Settings window.

use egui::{Context, Ui};
use photogon_core::cms::{Space, Tone};

use super::{ColorSettings, Listed, Method, Pick, Policy, all_profiles};
use crate::app::PhotogonApp;
use crate::dialogs::{Outcome, frame_sized};
use crate::widgets::ComboBox;

/// The ending of files with color settings.
const ENDING: &str = "photogon-color";

pub struct ColorDialog {
    set: ColorSettings,
    profiles: Vec<Listed>,
    error: Option<String>,
}

impl ColorDialog {
    pub fn new(set: ColorSettings) -> Self {
        Self {
            set,
            profiles: all_profiles(),
            error: None,
        }
    }

    /// The set at the top, with Load and Save.
    fn sets(&mut self, app: &mut PhotogonApp, ui: &mut Ui) {
        let ready = ColorSettings::ready_made();
        let known = ready.contains(&self.set);
        let shown = match known {
            true => self.set.name.clone(),
            false => "Custom".into(),
        };
        let mut chosen = None;
        ui.horizontal(|ui| {
            ComboBox::from_label("Settings")
                .selected_text(shown)
                .width(180.0)
                .show_ui(ui, |ui| {
                    for r in &ready {
                        if ui.selectable_label(*r == self.set, &r.name).clicked() {
                            chosen = Some(r.clone());
                        }
                    }
                });
            if ui.button("Load…").clicked() {
                chosen = self.load(app);
            }
            if ui.button("Save…").clicked() {
                self.save(app);
            }
        });
        if let Some(set) = chosen {
            self.set = set;
        }
    }

    fn load(&mut self, app: &mut PhotogonApp) -> Option<ColorSettings> {
        let path = app
            .picker
            .open_kind(None, &[("Color settings", &[ENDING])])?;
        let read = std::fs::read(&path).map_err(|e| e.to_string());
        let set = read.and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string()));
        self.error = set.as_ref().err().cloned();
        set.ok()
    }

    fn save(&mut self, app: &mut PhotogonApp) {
        let kinds: &[(&str, &[&str])] = &[("Color settings", &[ENDING])];
        let name = format!("My settings.{ENDING}");
        let Some(path) = app.picker.save(None, &name, kinds) else {
            return;
        };
        let mut set = self.set.clone();
        set.name = path
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let text = serde_json::to_vec_pretty(&set).map_err(|e| e.to_string());
        let done = text.and_then(|t| std::fs::write(&path, t).map_err(|e| e.to_string()));
        self.error = done.err();
    }

    fn body(&mut self, app: &mut PhotogonApp, ui: &mut Ui) {
        self.sets(app, ui);
        ui.separator();
        ui.strong("Working Spaces");
        let list = &self.profiles;
        let set = &mut self.set;
        profile(ui, "RGB", list, Space::Rgb, &mut set.rgb);
        profile(ui, "CMYK", list, Space::Cmyk, &mut set.cmyk);
        tone(ui, "Gray", &mut set.gray, &Tone::ALL);
        let inks: Vec<_> = Tone::ALL
            .into_iter()
            .filter(|t| !matches!(t, Tone::Gamma(_)))
            .collect();
        tone(ui, "Spot", &mut set.spot, &inks);
        ui.separator();
        ui.strong("Color Management Policies");
        for (policy, name) in set.policies.iter_mut().zip(["RGB", "CMYK", "Gray"]) {
            policies(ui, name, policy);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Profile Mismatches:");
            ui.checkbox(&mut set.ask_mismatch, "Ask When Opening");
            ui.checkbox(&mut set.ask_paste, "Ask When Pasting");
        });
        ui.horizontal(|ui| {
            ui.label("Missing Profiles:");
            // The same words stand above for another thing.
            let ask = ui.checkbox(&mut set.ask_missing, "Ask When Opening");
            ask.widget_info(|| {
                let kind = egui::Role::CheckBox;
                egui::WidgetInfo::selected(
                    kind,
                    true,
                    set.ask_missing,
                    "Ask about missing profiles",
                )
            });
        });
        ui.separator();
        ui.strong("Conversion Options");
        ComboBox::from_label("Intent")
            .selected_text(set.method.intent().label())
            .width(180.0)
            .show_ui(ui, |ui| {
                for m in Method::ALL {
                    ui.selectable_value(&mut set.method, m, m.intent().label());
                }
            });
        ui.checkbox(&mut set.black_point, "Use Black Point Compensation")
            .on_hover_text("Black in one space becomes black in the other, and the shades between keep their steps");
        ui.horizontal(|ui| {
            ui.checkbox(&mut set.type_gamma_on, "Blend Text Colors Using Gamma:")
                .on_hover_text("How the edges of type are mixed with what is below. Photoshop starts with 1.45");
            let gamma = egui::DragValue::new(&mut set.type_gamma).range(1.0..=2.2);
            ui.add_enabled(set.type_gamma_on, gamma.speed(0.01).fixed_decimals(2));
        });
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
    }
}

fn profile(ui: &mut Ui, name: &str, list: &[Listed], space: Space, pick: &mut Pick) {
    let fits: Vec<_> = list.iter().filter(|l| l.profile.space() == space).collect();
    let known = fits
        .iter()
        .find(|l| l.from == *pick)
        .map(|l| l.name.clone());
    let shown = known.unwrap_or_else(|| match pick {
        Pick::BuiltIn(name) => name.clone(),
        Pick::File(path) => path.display().to_string(),
    });
    ComboBox::from_label(name)
        .selected_text(shown)
        .width(280.0)
        .show_ui(ui, |ui| {
            for l in fits {
                ui.selectable_value(pick, l.from.clone(), &l.name);
            }
        });
}

fn tone(ui: &mut Ui, name: &str, tone: &mut Tone, list: &[Tone]) {
    // For a spot ink no growth at all is the plainest choice.
    let label = |t: Tone| match t {
        Tone::Srgb if name == "Spot" => "No Dot Gain".to_owned(),
        t => t.label(),
    };
    ComboBox::from_label(name)
        .selected_text(label(*tone))
        .width(180.0)
        .show_ui(ui, |ui| {
            for t in list {
                ui.selectable_value(tone, *t, label(*t));
            }
        });
}

fn policies(ui: &mut Ui, name: &'static str, policy: &mut Policy) {
    let convert = format!("Convert to Working {name}");
    let all = [
        (Policy::Off, "Off"),
        (Policy::Preserve, "Preserve Embedded Profiles"),
        (Policy::Convert, convert.as_str()),
    ];
    let shown = all.iter().find(|a| a.0 == *policy).map_or("", |a| a.1);
    ui.push_id(("policy", name), |ui| {
        ComboBox::from_label(&format!("{name} pictures"))
            .selected_text(shown)
            .width(220.0)
            .show_ui(ui, |ui| {
                for (p, text) in all {
                    ui.selectable_value(policy, p, text);
                }
            });
    });
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut ColorDialog) -> Outcome {
    match frame_sized(ctx, "Color Settings", "OK", 400.0, |ui| {
        dialog.body(app, ui)
    }) {
        Some(true) => {
            app.use_color_settings(dialog.set.clone());
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
