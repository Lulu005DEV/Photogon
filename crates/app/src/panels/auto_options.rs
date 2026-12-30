//! The Auto button of Levels and Curves. Alt+click, or a right click, opens
//! what it goes by: Auto Color Correction Options.

use egui::{Button, DragValue, Popup, PopupCloseBehavior, SetOpenCommand, Ui};
use photogon_core::adjust::LevelsSet;
use photogon_core::adjust::auto_options::{AutoOptions, Way, auto_plan};

use super::adjust_session::Session;
use crate::app::PhotogonApp;
use crate::color_picker::solid_box;

/// What Auto of one adjustment remembers.
#[derive(Default)]
pub struct Auto {
    /// `None` until something was changed here: the ones in the settings.
    pub options: Option<AutoOptions>,
    pub defaults: AutoOptions,
    /// Auto was asked for and needs the picture's pixels.
    pub wanted: bool,
    /// The options are to be kept in the settings.
    pub save: bool,
}

impl Auto {
    fn now(&self) -> AutoOptions {
        self.options.unwrap_or(self.defaults)
    }
}

/// The button; `answer` has the outcome.
pub fn button(ui: &mut Ui, can: bool, s: &mut Session) {
    let tip = "Stretches the tones to their darkest and lightest values. Alt+click, or a right \
               click, opens Auto Color Correction Options";
    let button = ui.add_enabled(can, Button::new("Auto")).on_hover_text(tip);
    let alt = ui.input(|i| i.modifiers.alt);
    let more = ui.add_enabled(can, Button::new("Options…"));
    let more = more.on_hover_text("What Auto does, and how far");
    let open = more.clicked() || button.secondary_clicked() || (alt && button.clicked());
    // With the options open, the picture shows what they do.
    s.auto.wanted |= open || button.clicked();
    Popup::menu(&more)
        .open_memory(open.then_some(SetOpenCommand::Bool(true)))
        .style(egui::style::StyleModifier::default())
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| options(ui, &mut s.auto));
}

fn options(ui: &mut Ui, auto: &mut Auto) {
    let before = auto.now();
    let mut o = before;
    ui.set_min_width(270.0);
    ui.strong("Auto Color Correction Options");
    ui.add_space(4.0);
    ui.label("Algorithms");
    for (way, name) in Way::ALL {
        ui.radio_value(&mut o.way, way, name);
    }
    ui.checkbox(&mut o.snap, "Snap Neutral Midtones");
    ui.separator();
    ui.label("Target Colors & Clipping");
    egui::Grid::new("auto-targets").show(ui, |ui| {
        let clip = |ui: &mut Ui, v: &mut f32, name: &str| {
            ui.label("Clip:");
            let field = DragValue::new(v).range(0.0..=9.99).speed(0.01);
            let field = ui.add(field.fixed_decimals(2).suffix(" %"));
            super::named::number(field, name, 0.0);
        };
        ui.label("Shadows:");
        solid_box(ui, "Target Shadow Color", &mut o.shadows);
        clip(ui, &mut o.clip[0], "Shadows clip");
        ui.end_row();
        ui.label("Midtones:");
        solid_box(ui, "Target Midtone Color", &mut o.midtones);
        ui.end_row();
        ui.label("Highlights:");
        solid_box(ui, "Target Highlight Color", &mut o.highlights);
        clip(ui, &mut o.clip[1], "Highlights clip");
        ui.end_row();
    });
    ui.horizontal(|ui| {
        if ui.button("Save as defaults").clicked() {
            auto.save = true;
            ui.close();
        }
        if ui.button("OK").clicked() {
            ui.close();
        }
    });
    if o != before {
        (auto.options, auto.wanted) = (Some(o), true);
    }
}

/// The levels Auto stands for, once it was asked for and the pixels are here.
pub fn answer(s: &mut Session) -> Option<LevelsSet> {
    if !s.auto.wanted {
        return None;
    }
    let picture = s.picture.as_ref()?;
    s.auto.wanted = false;
    let all = auto_plan(&picture.image.px, &s.auto.now());
    s.picture = None;
    Some(all)
}

/// Passes the saved options on, and saves new ones when told to.
pub fn sync(app: &mut PhotogonApp, s: &mut Session) {
    if std::mem::take(&mut s.auto.save) {
        app.settings.auto = s.auto.now();
        app.status = "Auto uses these options from now on.".into();
    }
    s.auto.defaults = app.settings.auto;
}
