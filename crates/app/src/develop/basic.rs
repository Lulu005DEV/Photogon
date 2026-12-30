//! Light, Color and Effects.

use egui::{Color32, Ui};
use photogon_core::develop::knobs::{
    BLACKS, CLARITY, DEHAZE, EXPOSURE, SATURATION, TEMPERATURE, TEXTURE, TINT, VIBRANCE,
};
use photogon_core::develop::settings::{GRAIN, Geometry, Glow, GlowKind, Optics, VIGNETTE};
use photogon_core::develop::{Curve, Grading, auto};

use super::rows::{TINTS, WARMTH, knob, part, row};
use super::session::{Pick, Session};
use crate::icons::{self, Icon};
use crate::widgets::ComboBox;

impl Session {
    pub(super) fn auto(&mut self) {
        if let Some(source) = self.photo().ready().cloned() {
            *self.now() = auto(&source, &self.photo().now.clone());
        }
    }

    pub(super) fn reset(&mut self) {
        let start = self.photo().start.clone();
        *self.now() = start;
        self.crop = Default::default();
        (self.mask.at, self.repair.chosen) = (None, None);
    }
}

/// Whether panel `i` of Edit changes anything.
pub(super) fn used(s: &Session, i: usize) -> bool {
    let (d, start) = (&s.photo().now, &s.photo().start);
    let k = |range: std::ops::RangeInclusive<usize>| range.into_iter().any(|i| d.knobs.0[i] != 0.0);
    match i {
        0 => k(EXPOSURE..=BLACKS),
        1 => d.kelvin.is_some() || k(TEMPERATURE..=TINT) || k(VIBRANCE..=SATURATION),
        2 => {
            k(TEXTURE..=DEHAZE) || d.vignette[0] != 0.0 || d.grain[0] != 0.0 || d.glow.amount != 0.0
        }
        3 => d.curve != Curve::default(),
        4 => d.mixer.iter().flatten().any(|v| *v != 0.0) || !d.points.is_empty(),
        5 => d.grading != Grading::default(),
        6 => d.sharpen != start.sharpen || d.noise != start.noise,
        7 => d.optics != Optics::default(),
        8 => d.geometry != Geometry::default(),
        _ => d.calibration.iter().any(|v| *v != 0.0),
    }
}

pub(super) fn light(s: &mut Session, ui: &mut Ui) {
    let k = &mut s.now().knobs;
    for i in EXPOSURE..=BLACKS {
        knob(ui, k, i);
    }
}

const LIGHTS: [(&str, f32, f32); 7] = [
    ("Daylight", 5500.0, 10.0),
    ("Cloudy", 6500.0, 10.0),
    ("Shade", 7500.0, 10.0),
    ("Tungsten", 2850.0, 0.0),
    ("Fluorescent", 3800.0, 21.0),
    ("Flash", 5500.0, 0.0),
    ("Candle", 1900.0, 0.0),
];

pub(super) fn color(s: &mut Session, ui: &mut Ui) {
    let shot = s.photo().ready().and_then(|p| p.as_shot);
    ui.horizontal(|ui| {
        let on = s.pick == Some(Pick::White);
        let tip = "White balance: click something that should be gray (I)";
        if icons::button(ui, Icon::Eyedropper, tip, on, 24.0).clicked() {
            s.pick = (!on).then_some(Pick::White);
        }
        if let Some(shot) = shot {
            light_named(s, ui, shot);
        } else {
            ui.weak("White Balance");
        }
    });
    if let Some(shot) = shot {
        let shot = [shot[0].round(), shot[1].round() + 0.0];
        let mut v = s.photo().now.kelvin.unwrap_or(shot);
        let [k, t] = &mut v;
        let mut changed = row(
            ui,
            "Temperature",
            k,
            (2000.0, 50000.0),
            shot[0],
            Some(&WARMTH),
        );
        changed |= row(ui, "Tint", t, (-150.0, 150.0), shot[1], Some(&TINTS));
        if changed {
            s.now().kelvin = (v != shot).then_some(v);
        }
    } else {
        let k = &mut s.now().knobs;
        knob(ui, k, TEMPERATURE);
        knob(ui, k, TINT);
    }
    let k = &mut s.now().knobs;
    knob(ui, k, VIBRANCE);
    knob(ui, k, SATURATION);
}

fn light_named(s: &mut Session, ui: &mut Ui, shot: [f32; 2]) {
    let now = s.photo().now.kelvin;
    let name = match now {
        None => "As Shot",
        Some(v) => LIGHTS
            .iter()
            .find(|l| v == [l.1, l.2])
            .map_or("Custom", |l| l.0),
    };
    egui::ComboBox::from_id_salt("camera-raw-light")
        .selected_text(name)
        .width(130.0)
        .show_ui(ui, |ui| {
            if ui.selectable_label(now.is_none(), "As Shot").clicked() {
                s.now().kelvin = None;
            }
            for (n, k, t) in LIGHTS {
                if ui.selectable_label(name == n, n).clicked() {
                    s.now().kelvin = Some([k, t]);
                }
            }
        })
        .response
        .on_hover_text(format!(
            "The camera chose {:.0} K, tint {:+.0}",
            shot[0], shot[1]
        ));
}

const GLOWS: [(GlowKind, &str); 5] = [
    (GlowKind::Bloom, "Bloom"),
    (GlowKind::Diffusion, "Diffusion"),
    (GlowKind::Halation, "Halation"),
    (GlowKind::Motion, "Motion"),
    (GlowKind::Streak, "Streak"),
];

pub(super) fn effects(s: &mut Session, ui: &mut Ui) {
    let d = s.now();
    for i in [TEXTURE, CLARITY, DEHAZE] {
        knob(ui, &mut d.knobs, i);
    }
    part(ui, "GLOW");
    let g = &mut d.glow;
    let start = Glow::default();
    let name = GLOWS.iter().find(|n| n.0 == g.kind).map_or("", |n| n.1);
    ComboBox::from_label("Kind")
        .selected_text(name)
        .show_ui(ui, |ui| {
            for (k, n) in GLOWS {
                ui.selectable_value(&mut g.kind, k, n);
            }
        });
    row(ui, "Amount", &mut g.amount, (0.0, 100.0), 0.0, None);
    row(ui, "Radius", &mut g.size, (0.0, 100.0), start.size, None);
    row(ui, "Range", &mut g.range, (0.0, 100.0), start.range, None);
    let warm = [
        Color32::from_rgb(90, 150, 240),
        Color32::from_gray(190),
        Color32::from_rgb(240, 160, 70),
    ];
    row(
        ui,
        "Warmth",
        &mut g.warmth,
        (-100.0, 100.0),
        0.0,
        Some(&warm),
    );
    if matches!(g.kind, GlowKind::Motion | GlowKind::Streak) {
        row(ui, "Angle", &mut g.angle, (-90.0, 90.0), 0.0, None);
    }
    part(ui, "VIGNETTE");
    let names = ["Amount", "Midpoint", "Roundness", "Feather", "Highlights"];
    for (i, n) in names.into_iter().enumerate() {
        let low = if matches!(i, 0 | 2) { -100.0 } else { 0.0 };
        row(ui, n, &mut d.vignette[i], (low, 100.0), VIGNETTE[i], None);
    }
    part(ui, "GRAIN");
    for (i, n) in ["Amount", "Size", "Roughness"].into_iter().enumerate() {
        row(ui, n, &mut d.grain[i], (0.0, 100.0), GRAIN[i], None);
    }
}
