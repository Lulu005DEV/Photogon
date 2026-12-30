//! The HSB and Lab pickers of the Colour panel, and the colour readout.

use crate::widgets::Slider;
use egui::Ui;
use photogon_core::Rgba8;
use photogon_core::cms::Press;
use photogon_core::color::to_hex;
use photogon_core::color_spaces::{hsb_to_rgb, lab_to_rgb, rgb_to_hsb, rgb_to_lab};
use serde::{Deserialize, Serialize};

use super::color::to_color32;
use crate::app::PhotogonApp;
use crate::color_picker::typed;

/// Which picker the Colour panel shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Picker {
    #[default]
    Square,
    Hsb,
    Lab,
    Cmyk,
}

impl Picker {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Square, "Hue Cube"),
        (Self::Hsb, "HSB sliders"),
        (Self::Cmyk, "CMYK sliders"),
        (Self::Lab, "Lab sliders"),
    ];
}

/// Sliders for one colour space. The numbers are kept between frames so a
/// grey keeps its hue and a colour outside sRGB keeps its Lab values.
fn sliders<const N: usize>(
    ui: &mut Ui,
    colour: &mut Rgba8,
    key: &str,
    rows: [(&str, std::ops::RangeInclusive<f32>); N],
    to_space: fn(Rgba8) -> [f32; 3],
    from_space: fn([f32; 3]) -> Rgba8,
) {
    let id = ui.make_persistent_id(key);
    let mut values: [f32; 3] = match ui.data(|d| d.get_temp::<([f32; 3], Rgba8)>(id)) {
        Some((v, rgb)) if rgb == *colour => v,
        _ => to_space(*colour),
    };
    ui.spacing_mut().slider_width = ui.available_width().min(160.0);
    let mut changed = false;
    for (value, (name, range)) in values.iter_mut().zip(rows) {
        changed |= ui.add(Slider::new(value, range).text(name)).changed();
    }
    if changed {
        *colour = from_space(values);
    }
    ui.data_mut(|d| d.insert_temp(id, (values, *colour)));
}

pub fn hsb(ui: &mut Ui, colour: &mut Rgba8) {
    let rows = [
        ("Hue", 0.0..=360.0),
        ("Saturation", 0.0..=100.0),
        ("Brightness", 0.0..=100.0),
    ];
    sliders(ui, colour, "hsb", rows, rgb_to_hsb, hsb_to_rgb);
}

/// Sliders for the inks of the picture's press, or of the working one.
pub fn cmyk(ui: &mut Ui, press: Option<&Press>, colour: &mut Rgba8) {
    let Some(press) = press else {
        ui.weak("The press profile could not be read.");
        return;
    };
    let mut inks = typed::inks_of(press, *colour).map(|v| v * 100.0);
    ui.spacing_mut().slider_width = ui.available_width().min(160.0);
    let mut changed = false;
    for (value, name) in inks.iter_mut().zip(["C", "M", "Y", "K"]) {
        let slider = Slider::new(value, 0.0..=100.0).text(name).suffix("%");
        changed |= ui.add(slider.fixed_decimals(0)).changed();
    }
    if changed {
        *colour = typed::inks(press, inks.map(|v| v / 100.0));
    }
}

pub fn lab(ui: &mut Ui, colour: &mut Rgba8) {
    let rows = [
        ("L", 0.0..=100.0),
        ("a", -128.0..=127.0),
        ("b", -128.0..=127.0),
    ];
    sliders(ui, colour, "lab", rows, rgb_to_lab, |v| lab_to_rgb(v).0);
    let id = ui.make_persistent_id("lab");
    let kept = ui.data(|d| d.get_temp::<([f32; 3], Rgba8)>(id));
    if let Some((values, _)) = kept
        && !lab_to_rgb(values).1
    {
        ui.colored_label(
            crate::theme::accent(),
            "Outside sRGB: the nearest displayable color is used.",
        );
    }
}

/// "RGB 12 34 56 · HSB 210° 80% 60% · Lab 40 3 -20" for a colour.
pub fn describe(c: Rgba8) -> String {
    let [h, s, b] = rgb_to_hsb(c);
    let [l, a, bb] = rgb_to_lab(c);
    format!(
        "RGB {} {} {}  ·  HSB {h:.0}° {s:.0}% {b:.0}%  ·  Lab {l:.0} {a:.0} {bb:.0}  ·  {}",
        c[0],
        c[1],
        c[2],
        to_hex(c)
    )
}

/// The foreground colour in every space, and the colour under the pointer
/// (on the canvas, or on the desktop while the Eyedropper is dragged out).
/// Both lines wrap inside the panel and the pointer line keeps a fixed
/// height, so moving over the canvas never changes the panel's width or
/// shifts what sits below it.
pub fn readout(app: &PhotogonApp, ui: &mut Ui) {
    let wrapped = |ui: &mut Ui, text: String| {
        ui.add(egui::Label::new(egui::RichText::new(text).weak()).wrap());
    };
    wrapped(ui, describe(app.foreground));
    let under = app.pointer_colour();
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 14.0), egui::Sense::hover());
        match under {
            Some(c) => ui.painter().rect_filled(rect, 2.0, to_color32(c)),
            None => ui.painter().rect_stroke(
                rect,
                2.0,
                ui.visuals().widgets.noninteractive.bg_stroke,
                egui::StrokeKind::Inside,
            ),
        };
        ui.vertical(|ui| {
            let line = ui.text_style_height(&egui::TextStyle::Body);
            ui.set_min_height(line * 3.0);
            wrapped(
                ui,
                under.map_or_else(|| "Under the pointer: nothing".to_owned(), describe),
            );
        });
    });
}
