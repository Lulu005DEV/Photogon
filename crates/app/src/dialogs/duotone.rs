//! The ink list in the Duotone options.

use egui::Ui;
use photogon_core::mode::{Duotone, Ink};

use crate::color_picker::rgb_box;

const NAMES: [&str; 4] = ["Ink 1", "Ink 2", "Ink 3", "Ink 4"];
/// What the five curve sliders stand for.
const STOPS: [&str; 5] = ["0%", "25%", "50%", "75%", "100%"];

pub fn body(ui: &mut Ui, duotone: &mut Duotone) {
    ui.weak("The picture becomes gray, printed with these inks. Each ink's curve is how much of it goes down at each gray level (white at left).");
    let mut remove = None;
    for (n, ink) in duotone.inks.iter_mut().enumerate() {
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(NAMES[n]);
            rgb_box(ui, &format!("{} color", NAMES[n]), &mut ink.color);
            if n > 0 && ui.small_button("Remove").clicked() {
                remove = Some(n);
            }
        });
        ui.horizontal(|ui| {
            for (value, stop) in ink.curve.iter_mut().zip(STOPS) {
                ui.add(
                    egui::DragValue::new(value)
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .max_decimals(2),
                )
                .on_hover_text(format!("Ink laid down where the picture is {stop} dark"));
            }
        });
    }
    if let Some(n) = remove {
        duotone.inks.remove(n);
    }
    if duotone.inks.len() < NAMES.len() && ui.button("Add ink").clicked() {
        duotone.inks.push(Ink::linear([128, 128, 128]));
    }
}
