//! The settings at the right of the Merge to HDR Pro window.

use egui::Ui;
use photogon_core::Depth;

use super::Work;
use crate::widgets::{ComboBox, Slider};

pub(super) fn controls(ui: &mut Ui, w: &mut Work) {
    ui.add_space(6.0);
    let ghosts = ui.checkbox(&mut w.how.ghosts, "Remove Ghosts");
    w.stale |= ghosts
        .on_hover_text(
            "What moved between the pictures is taken from one of them, the one with the bright \
             frame below",
        )
        .changed();
    ui.separator();
    let before = w.depth;
    let modes = [
        (Depth::Float, "32 Bit"),
        (Depth::Sixteen, "16 Bit"),
        (Depth::Eight, "8 Bit"),
    ];
    let now = modes.iter().find(|m| m.0 == before).map_or("", |m| m.1);
    ComboBox::from_label("Mode")
        .selected_text(now)
        .show_ui(ui, |ui| {
            for (depth, name) in modes {
                ui.selectable_value(&mut w.depth, depth, name);
            }
        });
    w.redraw |= before != w.depth;
    ui.add_space(6.0);
    if w.depth == Depth::Float {
        ui.strong("White Point Preview");
        let slider = Slider::new(&mut w.white, -4.0..=10.0).max_decimals(2);
        w.redraw |= ui
            .add(slider.text("Stops").suffix(" EV"))
            .on_hover_text("How bright the light is that is shown as white. Only for the eye")
            .changed();
        ui.add_space(6.0);
        ui.checkbox(&mut w.finish_raw, "Complete Toning in Camera Raw")
            .on_hover_text("The picture becomes a smart object and opens in Camera Raw");
        return;
    }
    ui.strong("Local Adaptation");
    w.redraw |= crate::panels::fx_controls::controls(ui, &mut w.tone);
    if ui.button("Reset").clicked() {
        w.tone = photogon_core::filter::fx::Fx::new(w.tone.kind);
        w.redraw = true;
    }
}
