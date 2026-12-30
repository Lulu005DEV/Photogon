//! The settings of the Crop tool.

use egui::Ui;

use super::crop::RATIOS;
use super::rows::{row, title};
use super::session::Session;
use crate::widgets::ComboBox;

pub(super) fn show(s: &mut Session, ui: &mut Ui) {
    title(ui, "Crop");
    let mut ratio = s.crop.ratio.min(RATIOS.len() - 1);
    ComboBox::from_label("Aspect")
        .selected_text(RATIOS[ratio].0)
        .show_ui(ui, |ui| {
            for (i, (name, _)) in RATIOS.iter().enumerate() {
                ui.selectable_value(&mut ratio, i, *name);
            }
        });
    if ratio != s.crop.ratio {
        s.crop.ratio = ratio;
        let size = s.size();
        s.crop.upright = size.1 > size.0;
        s.shape_crop();
    }
    let fixed = RATIOS[ratio].1.is_some();
    let turn = ui
        .add_enabled(fixed, egui::Button::new("Swap Width and Height"))
        .on_hover_text("X");
    if turn.clicked() {
        s.swap_crop();
    }
    let mut angle = s.photo().now.crop.map_or(0.0, |c| c.angle);
    if row(ui, "Angle", &mut angle, (-45.0, 45.0), 0.0, None) {
        s.turn_to(angle);
    }
    let on = s.crop.straighten;
    let line = ui
        .add(egui::Button::new("Straighten").selected(on))
        .on_hover_text(crate::settings::keys(
            "Draw a line on the picture that should be level or upright (or Ctrl+drag)",
        ));
    if line.clicked() {
        s.crop.straighten = !on;
    }
    if ui.button("Reset Crop").clicked() {
        s.reset_crop();
    }
    ui.add_space(6.0);
    ui.weak("Drag the frame or its sides. Drag outside it to turn the picture.");
}
