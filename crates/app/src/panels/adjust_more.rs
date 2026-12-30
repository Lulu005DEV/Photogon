//! Controls for the colour adjustments added in 0.2: Photo Filter, Channel
//! Mixer, Selective Color, Color Lookup and Replace Color.

use egui::Ui;
use photogon_core::adjust::{Lookup, Matched, Replace};
use photogon_core::color::Rgba8;
use photogon_core::space::InkRows;

use super::adjust::slider;
use super::adjust_session::Session;
use super::dots;

use crate::color_picker::solid_box;
use crate::dialogs::preview::ViewMode;

/// Named filters, as colours.
const FILTERS: [(&str, [u8; 3]); 12] = [
    ("Warming (85)", [236, 138, 0]),
    ("Warming (81)", [235, 177, 19]),
    ("Cooling (80)", [0, 109, 255]),
    ("Cooling (82)", [0, 181, 255]),
    ("Sepia", [172, 122, 51]),
    ("Red", [234, 26, 26]),
    ("Orange", [249, 147, 8]),
    ("Yellow", [255, 232, 17]),
    ("Green", [25, 201, 25]),
    ("Blue", [29, 53, 217]),
    ("Violet", [155, 29, 234]),
    ("Underwater", [0, 194, 177]),
];

pub fn photo_filter(
    ui: &mut Ui,
    colour: &mut Rgba8,
    density: &mut i32,
    keep: &mut bool,
    s: &Session,
) {
    crate::widgets::ComboBox::from_label("Filter")
        .selected_text("Choose…")
        .show_ui(ui, |ui| {
            for (name, rgb) in FILTERS {
                if ui.selectable_label(colour[..3] == rgb, name).clicked() {
                    *colour = [rgb[0], rgb[1], rgb[2], 255];
                }
            }
        });
    ui.horizontal(|ui| {
        ui.label("Color");
        solid_box(ui, "Filter color", colour);
    });
    slider(ui, "Density", density, 0, 100);
    ui.checkbox(keep, "Preserve luminosity");
    if s.channels.len() == 5 {
        ui.weak("In CMYK the colors differ from Photoshop's, which has an ink profile of its own.");
    }
}

/// The rows of a picture in RGB, and those of one in CMYK.
type Rows<'a> = (&'a mut [[i32; 4]; 4], &'a mut Option<Box<InkRows>>);

pub fn channel_mixer(ui: &mut Ui, mono: &mut bool, (rows, inks): Rows, s: &mut Session) {
    ui.checkbox(mono, "Monochrome");
    if s.channels.len() == 5 {
        let rows = inks.get_or_insert_with(|| Box::new(PLAIN_INKS));
        return ink_mixer(ui, *mono, rows, s);
    }
    let row = if *mono {
        3
    } else {
        ui.horizontal(|ui| {
            ui.label("Output channel");
            let names = ["Red", "Green", "Blue"];
            dots::row(ui, "Output channel", &names, 0, &mut s.channel);
        });
        s.channel.min(2)
    };
    let values = &mut rows[row];
    slider(ui, "Red", &mut values[0], -200, 200);
    slider(ui, "Green", &mut values[1], -200, 200);
    slider(ui, "Blue", &mut values[2], -200, 200);
    slider(ui, "Constant", &mut values[3], -100, 100);
    let total: i32 = values[..3].iter().sum();
    ui.weak(format!("Total: {total}%"));
}

/// Every ink from itself, and an even mix for Monochrome.
const PLAIN_INKS: InkRows = [
    [100, 0, 0, 0, 0],
    [0, 100, 0, 0, 0],
    [0, 0, 100, 0, 0],
    [0, 0, 0, 100, 0],
    [40, 40, 20, 100, 0],
];

fn ink_mixer(ui: &mut Ui, mono: bool, rows: &mut InkRows, s: &mut Session) {
    let names = &s.channels[1..];
    let row = if mono {
        4
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.label("Output channel");
            dots::row(ui, "Output channel", names, 0, &mut s.channel);
        });
        s.channel.min(3)
    };
    let values = &mut rows[row];
    for (name, v) in names.iter().zip(values.iter_mut()) {
        slider(ui, name, v, -200, 200);
    }
    slider(ui, "Constant", &mut values[4], -100, 100);
    let total: i32 = values[..4].iter().sum();
    ui.weak(format!("Total: {total}%"));
}

const COLOURS: [&str; 9] = [
    "Reds", "Yellows", "Greens", "Cyans", "Blues", "Magentas", "Whites", "Neutrals", "Blacks",
];

pub fn selective_color(
    ui: &mut Ui,
    relative: &mut bool,
    shifts: &mut [[i32; 4]; 9],
    s: &mut Session,
) {
    let at = s.channel.min(COLOURS.len() - 1);
    let mut at = at;
    ui.horizontal(|ui| {
        dots::row(ui, "Colors", &COLOURS, 0, &mut at);
        ui.weak(COLOURS[at]);
    });
    s.channel = at;
    let v = &mut shifts[at];
    slider(ui, "Cyan", &mut v[0], -100, 100);
    slider(ui, "Magenta", &mut v[1], -100, 100);
    slider(ui, "Yellow", &mut v[2], -100, 100);
    slider(ui, "Black", &mut v[3], -100, 100);
    ui.horizontal(|ui| {
        ui.selectable_value(relative, true, "Relative");
        ui.selectable_value(relative, false, "Absolute");
    });
}

pub fn colour_lookup(ui: &mut Ui, lookup: &Lookup, s: &mut Session) {
    if ui.button("Load .cube or .3dl…").clicked() {
        s.load = true;
    }
    if lookup.name.is_empty() {
        ui.weak("No table loaded; the picture is unchanged.");
    } else {
        ui.label(format!("Table: {}", lookup.name));
    }
    super::adjust_load::note(ui, s);
}

pub fn replace_color(ui: &mut Ui, r: &mut Replace, s: &mut Session) {
    ui.horizontal(|ui| {
        ui.label("Color to replace");
        solid_box(ui, "Color to replace", &mut r.sample);
    });
    slider(ui, "Fuzziness", &mut r.fuzziness, 0, 200);
    let mask = match &s.picture {
        Some(p) => p
            .image
            .px
            .iter()
            .map(|c| (r.weight(*c) * 255.0) as u8)
            .collect(),
        None => Vec::new(),
    };
    if let Some(p) = s.picture.as_mut() {
        p.changed();
    }
    if let Some([red, green, blue]) = s.sample(ui, &mask) {
        r.sample = [red, green, blue, 255];
    }
    if let Some(p) = &mut s.picture {
        // The whole picture, or what will change in white.
        let picture = p.mode != ViewMode::Selection;
        ui.horizontal(|ui| {
            if ui.radio(!picture, "Selection").clicked() {
                p.mode = ViewMode::Selection;
            }
            if ui.radio(picture, "Image").clicked() {
                p.mode = ViewMode::Plain;
            }
        });
    }
    ui.weak("Click it to choose the color. White is what will change.");
    slider(ui, "Hue", &mut r.hue, -180, 180);
    slider(ui, "Saturation", &mut r.saturation, -100, 100);
    slider(ui, "Lightness", &mut r.lightness, -100, 100);
}

pub fn match_colour(ui: &mut Ui, m: &mut Matched, s: &mut Session) {
    if !s.sources.is_empty() {
        let at = s.source.min(s.sources.len() - 1);
        crate::widgets::ComboBox::from_label("Source")
            .selected_text(s.sources[at].0.clone())
            .show_ui(ui, |ui| {
                for (i, (name, stats)) in s.sources.iter().enumerate() {
                    if ui.selectable_label(i == at, name).clicked() {
                        s.source = i;
                        m.source = *stats;
                    }
                }
            });
    }
    slider(ui, "Luminance", &mut m.luminance, 0, 200);
    slider(ui, "Color Intensity", &mut m.intensity, 0, 200);
    slider(ui, "Fade", &mut m.fade, 0, 100);
    ui.checkbox(&mut m.neutralize, "Neutralize");
}
