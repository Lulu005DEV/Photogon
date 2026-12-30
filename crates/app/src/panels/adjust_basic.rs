//! Brightness/Contrast, Color Balance and Threshold.

use egui::Ui;
use photogon_core::adjust::bright::{BRIGHTNESS, CONTRAST, LEGACY};
use photogon_core::adjust::{Histogram, auto_brightness};

use super::adjust::slider;
use super::adjust_session::Session;
use super::levels;

pub fn brightness(
    ui: &mut Ui,
    (brightness, contrast): (&mut i32, &mut i32),
    legacy: &mut bool,
    histogram: Option<&Histogram>,
) {
    let tip = "Sets both from the picture: its middle tones and how flat it is";
    let auto = ui.add_enabled(histogram.is_some(), egui::Button::new("Auto"));
    if auto.on_hover_text(tip).clicked()
        && let Some(h) = histogram
    {
        (*brightness, *contrast) = auto_brightness(h, *legacy);
    }
    let (bright, (low, high)) = if *legacy {
        (LEGACY, (-LEGACY, LEGACY))
    } else {
        (BRIGHTNESS, CONTRAST)
    };
    slider(ui, "Brightness", brightness, -bright, bright);
    slider(ui, "Contrast", contrast, low, high);
    ui.checkbox(legacy, "Use Legacy")
        .on_hover_text("Shifts and stretches every value alike, so ends can be cut off");
}

const TONES: [&str; 3] = ["Shadows", "Midtones", "Highlights"];

pub fn balance(ui: &mut Ui, tones: [&mut [i32; 3]; 3], keep: &mut bool, s: &mut Session) {
    // The session counts from 0; Photoshop starts with the midtones.
    let mut tone = [1, 0, 2][s.channel.min(2)];
    crate::widgets::ComboBox::from_label("Tone")
        .selected_text(TONES[tone])
        .show_ui(ui, |ui| {
            for (i, name) in TONES.iter().enumerate() {
                ui.selectable_value(&mut tone, i, *name);
            }
        });
    s.show_channel([1, 0, 2][tone]);
    let [shadows, midtones, highlights] = tones;
    let v = match tone {
        0 => shadows,
        1 => midtones,
        _ => highlights,
    };
    slider(ui, "Cyan – Red", &mut v[0], -100, 100);
    slider(ui, "Magenta – Green", &mut v[1], -100, 100);
    slider(ui, "Yellow – Blue", &mut v[2], -100, 100);
    ui.checkbox(keep, "Preserve Luminosity");
}

pub fn threshold(ui: &mut Ui, level: &mut u8, histogram: Option<&Histogram>) {
    let mut at = f32::from(*level) / 255.0;
    if levels::one_stop(
        ui,
        "Threshold Level slider",
        &mut at,
        histogram.map(|h| &h[0]),
    ) {
        *level = (at * 255.0).round().clamp(1.0, 255.0) as u8;
    }
    slider(ui, "Threshold Level", level, 1, 255);
}
