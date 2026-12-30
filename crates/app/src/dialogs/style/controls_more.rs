//! The pages of satin, the overlays, and bevel with its contour and texture.

use egui::Ui;
use photogon_core::doc::{
    Bevel, BevelStyle, BevelTechnique, BevelTexture, ColorOverlay, GradientOverlay, Light,
    MAX_EFFECT, PatternOverlay, Satin,
};
use photogon_core::fill::Pattern;

use super::fields::{amount, blend, choice, contour, group, light, percent, pixels, row, under};
use super::pattern::pattern;
use super::widgets::gradient;

pub fn satin(ui: &mut Ui, s: &mut Satin, shared: &mut Light) {
    group(ui, "Structure");
    let color = Some(("Satin color", &mut s.color));
    blend(ui, "Blend Mode", &mut s.blend, color);
    percent(ui, "Opacity", &mut s.opacity);
    light(ui, &mut s.angle, None, &mut s.global_light, shared);
    pixels(ui, "Distance", &mut s.distance, MAX_EFFECT);
    pixels(ui, "Size", &mut s.size, MAX_EFFECT);
    contour(ui, "Contour", &mut s.contour, &mut s.anti_alias);
    under(ui, |ui| {
        ui.checkbox(&mut s.invert, "Invert");
    });
}

pub fn color_overlay(ui: &mut Ui, o: &mut ColorOverlay) {
    group(ui, "Color");
    let color = Some(("Overlay color", &mut o.color));
    blend(ui, "Blend Mode", &mut o.blend, color);
    percent(ui, "Opacity", &mut o.opacity);
}

pub fn gradient_overlay(ui: &mut Ui, o: &mut GradientOverlay) {
    group(ui, "Gradient");
    blend(ui, "Blend Mode", &mut o.blend, None);
    percent(ui, "Opacity", &mut o.opacity);
    gradient(ui, "Overlay gradient", &mut o.gradient);
}

pub fn pattern_overlay(ui: &mut Ui, o: &mut PatternOverlay, library: &[Pattern]) {
    group(ui, "Pattern");
    blend(ui, "Blend Mode", &mut o.blend, None);
    percent(ui, "Opacity", &mut o.opacity);
    pattern(ui, "Pattern", &mut o.pattern, library);
}

pub fn bevel(ui: &mut Ui, b: &mut Bevel, shared: &mut Light, stroked: bool) {
    group(ui, "Structure");
    choice(ui, "Style", &mut b.style, &BevelStyle::ALL);
    if b.style == BevelStyle::Stroke && !stroked {
        under(ui, |ui| {
            ui.weak("Switch on Stroke to give this something to shape.");
        });
    }
    choice(ui, "Technique", &mut b.technique, &BevelTechnique::ALL);
    amount(ui, "Depth", &mut b.depth, 1000.0);
    row(ui, "Direction", |ui| {
        ui.radio_value(&mut b.up, false, "Down");
        ui.radio_value(&mut b.up, true, "Up")
    });
    pixels(ui, "Size", &mut b.size, MAX_EFFECT);
    pixels(ui, "Soften", &mut b.soften, 16.0);
    group(ui, "Shading");
    let high = Some(&mut b.altitude);
    light(ui, &mut b.angle, high, &mut b.global_light, shared);
    contour(ui, "Gloss Contour", &mut b.gloss, &mut b.gloss_anti_alias);
    let color = Some(("Highlight color", &mut b.highlight_color));
    blend(ui, "Highlight Mode", &mut b.highlight_blend, color);
    percent(ui, "Highlight Opacity", &mut b.highlight_opacity);
    let color = Some(("Bevel shadow color", &mut b.shadow_color));
    blend(ui, "Shadow Mode", &mut b.shadow_blend, color);
    percent(ui, "Shadow Opacity", &mut b.shadow_opacity);
}

/// The page under Bevel & Emboss that shapes the slope.
pub fn bevel_contour(ui: &mut Ui, b: &mut Bevel) {
    group(ui, "Elements");
    ui.add_enabled_ui(b.contour_on, |ui| {
        contour(ui, "Contour", &mut b.contour, &mut b.contour_anti_alias);
        amount(ui, "Range", &mut b.contour_range, 100.0);
    });
    b.contour_range = b.contour_range.max(1.0);
}

pub fn bevel_texture(ui: &mut Ui, t: &mut BevelTexture, library: &[Pattern]) {
    group(ui, "Elements");
    ui.add_enabled_ui(t.enabled, |ui| {
        pattern(ui, "Pattern", &mut t.pattern, library);
        row(ui, "Depth", |ui| {
            ui.spacing_mut().slider_width = 150.0;
            let slider = crate::widgets::Slider::new(&mut t.depth, -1000.0..=1000.0);
            ui.add(slider.max_decimals(0).suffix(" %"))
        });
        under(ui, |ui| {
            ui.checkbox(&mut t.invert, "Invert");
        });
    });
}
