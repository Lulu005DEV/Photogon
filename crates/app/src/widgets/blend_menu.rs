//! The list of blend modes. Those the picture's color mode or bit depth does
//! not have are greyed out, except one that is already chosen.

use egui::{Id, Ui};
use photogon_core::blend::BlendMode;
use photogon_core::mode::ColorMode;
use photogon_core::paint::Place;

use crate::app::PhotogonApp;

fn place() -> Id {
    Id::unique("picture-kind")
}

/// Remembers what the picture in front is, for every list of this frame.
pub fn notice(app: &PhotogonApp, ctx: &egui::Context) {
    let kind = app.tab().map_or((ColorMode::Rgb, false), |t| {
        (t.doc.info.mode.clone(), t.doc.is_light())
    });
    ctx.data_mut(|d| d.insert_temp(place(), kind));
}

/// The color mode of the picture in front.
pub fn picture_mode(ui: &Ui) -> ColorMode {
    let kind = ui.data(|d| d.get_temp::<(ColorMode, bool)>(place()));
    kind.map_or(ColorMode::Rgb, |k| k.0)
}

/// The entries, with Pass Through first for a group.
pub fn blend_modes(ui: &mut Ui, chosen: &mut BlendMode, group: bool) {
    if group {
        let pass = BlendMode::PassThrough;
        ui.selectable_value(chosen, pass, pass.label());
    }
    for m in BlendMode::ALL {
        if entry(ui, m, *chosen == m) {
            *chosen = m;
        }
    }
}

/// The entries for a tool that paints: Behind and Clear come after Dissolve.
pub fn paint_modes(ui: &mut Ui, chosen: &mut BlendMode, place: &mut Place) {
    for m in BlendMode::ALL {
        if entry(ui, m, *place == Place::Over && *chosen == m) {
            (*chosen, *place) = (m, Place::Over);
        }
        if m != BlendMode::Dissolve {
            continue;
        }
        for (p, name, tip) in [
            (
                Place::Behind,
                "Behind",
                "Paints only where the layer is clear, under what is there.",
            ),
            (
                Place::Clear,
                "Clear",
                "Takes the layer's pixels away, like the Eraser.",
            ),
        ] {
            let button = egui::Button::selectable(*place == p, name);
            if ui.add(button).on_hover_text(tip).clicked() {
                (*chosen, *place) = (BlendMode::Normal, p);
            }
        }
    }
}

/// One mode; greyed out if the picture's color mode or depth lacks it.
fn entry(ui: &mut Ui, m: BlendMode, on: bool) -> bool {
    let kind = ui.data(|d| d.get_temp::<(ColorMode, bool)>(place()));
    let (mode, light) = kind.unwrap_or((ColorMode::Rgb, false));
    let entry = egui::Button::selectable(on, m.label());
    let mut entry = ui.add_enabled(mode.has_blend(light, m), entry);
    if m == BlendMode::Dissolve {
        entry = entry.on_hover_text("The grain is Photogon's own, not the one Photoshop has.");
    }
    let why = if light {
        "Not for pictures with 32 bits a channel."
    } else {
        "Not in this color mode."
    };
    entry.on_disabled_hover_text(why).clicked()
}
