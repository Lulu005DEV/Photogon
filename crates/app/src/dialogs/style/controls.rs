//! The pages of shadows, glows and strokes.

use egui::Ui;
use photogon_core::doc::{
    Glow, GlowSource, GlowTechnique, Light, MAX_EFFECT, Outline, Shadow, StrokeFill, StrokePosition,
};
use photogon_core::fill::{GradientFill, Pattern, PatternFill};

use super::fields::{amount, blend, choice, contour, group, light, percent, pixels, row, under};
use super::pattern::pattern;
use super::widgets::gradient;
use crate::color_picker::color_box;

pub fn shadow(ui: &mut Ui, s: &mut Shadow, shared: &mut Light, inner: bool) {
    group(ui, "Structure");
    let color = Some(("Shadow color", &mut s.color));
    blend(ui, "Blend Mode", &mut s.blend, color);
    percent(ui, "Opacity", &mut s.opacity);
    light(ui, &mut s.angle, None, &mut s.global_light, shared);
    pixels(ui, "Distance", &mut s.distance, MAX_EFFECT);
    let spread = if inner { "Choke" } else { "Spread" };
    amount(ui, spread, &mut s.spread, 100.0);
    pixels(ui, "Size", &mut s.size, MAX_EFFECT);
    group(ui, "Quality");
    contour(ui, "Contour", &mut s.contour, &mut s.anti_alias);
    amount(ui, "Noise", &mut s.noise, 100.0);
    if !inner {
        under(ui, |ui| {
            ui.checkbox(&mut s.knocked_out, "Layer Knocks Out Drop Shadow")
                .on_hover_text("The shadow does not show through a layer with a faded fill");
        });
    }
}

pub fn glow(ui: &mut Ui, g: &mut Glow, inner: bool) {
    group(ui, "Structure");
    blend(ui, "Blend Mode", &mut g.blend, None);
    percent(ui, "Opacity", &mut g.opacity);
    amount(ui, "Noise", &mut g.noise, 100.0);
    let mut graded = g.gradient.is_some();
    row(ui, "Fill", |ui| {
        let r = ui.selectable_value(&mut graded, false, "Color");
        if !graded {
            color_box(ui, "Glow color", &mut g.color);
        }
        ui.selectable_value(&mut graded, true, "Gradient");
        r
    });
    if graded != g.gradient.is_some() {
        g.gradient = graded.then(GradientFill::default);
    }
    if let Some(grad) = &mut g.gradient {
        ui.weak("Left end: where the glow fades out. Right end: at the edge.");
        gradient(ui, "Glow gradient", grad);
    }
    group(ui, "Elements");
    let kinds = [
        (GlowTechnique::Softer, "Softer"),
        (GlowTechnique::Precise, "Precise"),
    ];
    choice(ui, "Technique", &mut g.technique, &kinds);
    if inner {
        row(ui, "Source", |ui| {
            ui.radio_value(&mut g.source, GlowSource::Center, "Center");
            ui.radio_value(&mut g.source, GlowSource::Edge, "Edge")
        });
    }
    let spread = if inner { "Choke" } else { "Spread" };
    amount(ui, spread, &mut g.spread, 100.0);
    pixels(ui, "Size", &mut g.size, MAX_EFFECT);
    group(ui, "Quality");
    contour(ui, "Contour", &mut g.contour, &mut g.anti_alias);
    amount(ui, "Range", &mut g.range, 100.0);
}

pub fn stroke(ui: &mut Ui, s: &mut Outline, library: &[Pattern]) {
    group(ui, "Structure");
    pixels(ui, "Size", &mut s.size, MAX_EFFECT);
    let places = [
        (StrokePosition::Outside, "Outside"),
        (StrokePosition::Inside, "Inside"),
        (StrokePosition::Center, "Center"),
    ];
    choice(ui, "Position", &mut s.position, &places);
    blend(ui, "Blend Mode", &mut s.blend, None);
    percent(ui, "Opacity", &mut s.opacity);
    group(ui, "Fill Type");
    let kind = |f: &StrokeFill| match f {
        StrokeFill::Color => 0,
        StrokeFill::Gradient(_) => 1,
        StrokeFill::Pattern(_) => 2,
    };
    let mut chosen = kind(&s.fill);
    let kinds = [(0, "Color"), (1, "Gradient"), (2, "Pattern")];
    choice(ui, "Fill Type", &mut chosen, &kinds);
    if chosen != kind(&s.fill) {
        s.fill = match chosen {
            1 => StrokeFill::Gradient(GradientFill::default()),
            2 => StrokeFill::Pattern(PatternFill::default()),
            _ => StrokeFill::Color,
        };
    }
    match &mut s.fill {
        StrokeFill::Color => {
            row(ui, "Color", |ui| {
                color_box(ui, "Stroke color", &mut s.color)
            });
        }
        StrokeFill::Gradient(g) => gradient(ui, "Stroke gradient", g),
        StrokeFill::Pattern(p) => pattern(ui, "Pattern", p, library),
    }
}
