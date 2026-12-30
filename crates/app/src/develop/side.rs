//! The panels at the right: those of Edit under each other, or the settings
//! of the tool in hand.

use egui::{CollapsingHeader, RichText, ScrollArea, Ui};

use super::session::{Kit, Session};
use super::{
    basic, crop_panel, curve, detail, grading, looks, mask_panel, mixer, repair_panel, scopes,
};
use crate::panels::adjust_session;
use crate::theme;

/// What the panels remember while the window is open.
pub struct SideState {
    pub open: [bool; PANELS.len()],
    /// The curve on show: 0 for the sliders, then all colors, red, green and
    /// blue. And what its graph keeps.
    pub curve: usize,
    pub graph: adjust_session::Session,
    /// Which of hue, saturation and luminance the mixer shows, or a color.
    pub mixer: usize,
    pub hue: usize,
    /// The chosen color of Point Color.
    pub point: usize,
    /// The wheel on show, or all of them.
    pub wheel: usize,
    /// The name being typed for a preset or a snapshot.
    pub name: String,
    pub looks: Vec<(String, photogon_core::develop::Develop)>,
    pub looks_read: bool,
    /// The button for a table of colors was pressed.
    pub load: bool,
    pub note: String,
}

impl Default for SideState {
    fn default() -> Self {
        let mut open = [false; PANELS.len()];
        open[0] = true;
        open[1] = true;
        Self {
            open,
            curve: 0,
            graph: Default::default(),
            mixer: 0,
            hue: 0,
            point: 0,
            wheel: 4,
            name: String::new(),
            looks: Vec::new(),
            looks_read: false,
            load: false,
            note: String::new(),
        }
    }
}

type Show = fn(&mut Session, &mut Ui);

/// The panels of Edit, in order; Ctrl+1 to Ctrl+9 open them.
pub const PANELS: [(&str, Show); 10] = [
    ("Light", basic::light),
    ("Color", basic::color),
    ("Effects", basic::effects),
    ("Curve", curve::show),
    ("Color Mixer", mixer::show),
    ("Color Grading", grading::show),
    ("Detail", detail::detail),
    ("Optics", detail::optics),
    ("Geometry", detail::geometry),
    ("Calibration", detail::calibration),
];

pub(super) fn show(s: &mut Session, dir: Option<&std::path::Path>, ui: &mut Ui) {
    ui.add_space(4.0);
    scopes::show(s, ui);
    ui.separator();
    ScrollArea::vertical()
        .id_salt("camera-raw-side")
        .auto_shrink([false, false])
        .show(ui, |ui| match s.kit {
            Kit::Edit | Kit::Zoom | Kit::Hand => edit(s, ui),
            Kit::Crop => crop_panel::show(s, ui),
            Kit::Heal | Kit::RedEye => repair_panel::panel(s, ui),
            Kit::Mask => mask_panel::panel(s, ui),
            Kit::Presets => looks::presets(s, dir, ui),
            Kit::Snapshots => looks::snapshots(s, ui),
        });
}

fn edit(s: &mut Session, ui: &mut Ui) {
    ui.horizontal(|ui| {
        if ui
            .button("Auto")
            .on_hover_text(crate::settings::keys(
                "Sets the sliders of Light from the picture (Ctrl+U)",
            ))
            .clicked()
        {
            s.auto();
        }
        let changed = s.photo().now != s.photo().start;
        if ui
            .add_enabled(changed, egui::Button::new("Reset"))
            .on_hover_text(crate::settings::keys("Puts every setting back (Ctrl+R)"))
            .clicked()
        {
            s.reset();
        }
    });
    for (i, (name, show)) in PANELS.iter().enumerate() {
        let used = basic::used(s, i);
        let mut text = RichText::new(*name).strong();
        if used {
            text = text.color(theme::accent());
        }
        let head = CollapsingHeader::new(text)
            .id_salt(("camera-raw-panel", i))
            .open(Some(s.side.open[i]))
            .show(ui, |ui| show(s, ui));
        if head.header_response.clicked() {
            s.side.open[i] = !s.side.open[i];
        }
        ui.separator();
    }
}
