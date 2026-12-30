//! Detail, Optics, Geometry and Calibration.

use egui::{Color32, Ui};
use photogon_core::develop::settings::{Geometry, NOISE, Optics, SHARPEN};

use super::picks::GUIDES;
use super::rows::{part, row};
use super::session::{Pick, Session};

pub(super) fn detail(s: &mut Session, ui: &mut Ui) {
    let start = s.photo().start.clone();
    let d = s.now();
    part(ui, "SHARPENING");
    let v = &mut d.sharpen;
    row(
        ui,
        "Amount",
        &mut v[0],
        (0.0, 150.0),
        start.sharpen[0],
        None,
    );
    row(ui, "Radius", &mut v[1], (0.5, 3.0), SHARPEN[1], None);
    row(ui, "Detail", &mut v[2], (0.0, 100.0), SHARPEN[2], None);
    row(ui, "Masking", &mut v[3], (0.0, 100.0), SHARPEN[3], None);
    let names = [
        "Luminance",
        "Detail",
        "Contrast",
        "Color",
        "Detail",
        "Smoothness",
    ];
    part(ui, "NOISE REDUCTION");
    for (i, n) in names.into_iter().enumerate() {
        let first = if i == 3 { start.noise[3] } else { NOISE[i] };
        row(ui, n, &mut d.noise[i], (0.0, 100.0), first, None);
    }
    ui.weak("Best judged at 100% or closer.");
}

const PURPLES: [Color32; 2] = [
    Color32::from_rgb(80, 90, 230),
    Color32::from_rgb(215, 70, 170),
];
const GREENS: [Color32; 2] = [
    Color32::from_rgb(200, 200, 60),
    Color32::from_rgb(60, 185, 160),
];

pub(super) fn optics(s: &mut Session, ui: &mut Ui) {
    let start = Optics::default();
    let o = &mut s.now().optics;
    part(ui, "DISTORTION");
    row(
        ui,
        "Distortion",
        &mut o.distortion,
        (-100.0, 100.0),
        0.0,
        None,
    );
    part(ui, "COLOR FRINGES");
    let sides = [
        [
            Color32::from_rgb(220, 70, 70),
            Color32::from_rgb(70, 200, 200),
        ],
        [
            Color32::from_rgb(70, 90, 225),
            Color32::from_rgb(215, 205, 70),
        ],
    ];
    row(
        ui,
        "Red / Cyan",
        &mut o.fringe[0],
        (-100.0, 100.0),
        0.0,
        Some(&sides[0]),
    );
    row(
        ui,
        "Blue / Yellow",
        &mut o.fringe[1],
        (-100.0, 100.0),
        0.0,
        Some(&sides[1]),
    );
    part(ui, "DEFRINGE");
    for (name, amount, hues, first, rail) in [
        (
            "Purple",
            &mut o.purple,
            &mut o.purple_hues,
            start.purple_hues,
            &PURPLES,
        ),
        (
            "Green",
            &mut o.green,
            &mut o.green_hues,
            start.green_hues,
            &GREENS,
        ),
    ] {
        row(
            ui,
            &format!("{name} Amount"),
            amount,
            (0.0, 20.0),
            0.0,
            None,
        );
        let [low, high] = hues;
        if row(ui, "Hue From", low, (0.0, 100.0), first[0], Some(rail)) {
            *high = high.max(*low + 10.0).min(100.0);
        }
        if row(ui, "Hue To", high, (0.0, 100.0), first[1], Some(rail)) {
            *low = low.min(*high - 10.0).max(0.0);
        }
    }
    part(ui, "LENS VIGNETTING");
    row(
        ui,
        "Vignetting",
        &mut o.vignette,
        (-100.0, 100.0),
        0.0,
        None,
    );
    row(ui, "Midpoint", &mut o.midpoint, (0.0, 100.0), 50.0, None);
}

pub(super) fn geometry(s: &mut Session, ui: &mut Ui) {
    let on = s.pick == Some(Pick::Guide);
    let count = s.photo().now.geometry.guides.len();
    ui.horizontal(|ui| {
        let tip =
            "Drag along up to four lines of the picture that should stand upright or lie level";
        if ui
            .selectable_label(on, "Draw Guides")
            .on_hover_text(tip)
            .clicked()
        {
            s.pick = (!on).then_some(Pick::Guide);
        }
        ui.weak(format!("{count} of {GUIDES}"));
        if ui
            .add_enabled(count > 0, egui::Button::new("Clear"))
            .clicked()
        {
            s.now().geometry.guides.clear();
        }
    });
    let start = Geometry::default();
    let g = &mut s.now().geometry;
    row(ui, "Vertical", &mut g.vertical, (-100.0, 100.0), 0.0, None);
    row(
        ui,
        "Horizontal",
        &mut g.horizontal,
        (-100.0, 100.0),
        0.0,
        None,
    );
    row(ui, "Rotate", &mut g.rotate, (-10.0, 10.0), 0.0, None);
    row(ui, "Aspect", &mut g.aspect, (-100.0, 100.0), 0.0, None);
    row(ui, "Scale", &mut g.scale, (50.0, 150.0), start.scale, None);
    row(ui, "Offset X", &mut g.shift[0], (-100.0, 100.0), 0.0, None);
    row(ui, "Offset Y", &mut g.shift[1], (-100.0, 100.0), 0.0, None);
    ui.checkbox(&mut g.fill, "Constrain Crop")
        .on_hover_text("Enlarges the picture until no empty corner shows");
}

pub(super) fn calibration(s: &mut Session, ui: &mut Ui) {
    let c = &mut s.now().calibration;
    let tint = [
        Color32::from_rgb(70, 190, 80),
        Color32::from_rgb(225, 80, 215),
    ];
    row(
        ui,
        "Shadows Tint",
        &mut c[0],
        (-100.0, 100.0),
        0.0,
        Some(&tint),
    );
    for (i, name) in ["Red", "Green", "Blue"].into_iter().enumerate() {
        part(ui, &format!("{} PRIMARY", name.to_uppercase()));
        row(
            ui,
            &format!("{name} Hue"),
            &mut c[1 + 2 * i],
            (-100.0, 100.0),
            0.0,
            None,
        );
        row(
            ui,
            &format!("{name} Saturation"),
            &mut c[2 + 2 * i],
            (-100.0, 100.0),
            0.0,
            None,
        );
    }
}
