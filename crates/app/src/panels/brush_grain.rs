//! The pages of Brush Settings for what breaks a brush up: its texture and a
//! second tip.

use std::sync::Arc;

use egui::{ComboBox, ScrollArea, Ui};
use photogon_core::fill::Builtin;
use photogon_core::paint::{Control, Meeting};

use super::brush_grid;
use super::brush_ui::{percent, pick, slider};
use crate::app::PhotogonApp;
use crate::patterns::PatternChoice;

/// A value from -1 to 1, shown in percent.
fn signed(ui: &mut Ui, name: &str, value: &mut f32) {
    let mut shown = *value * 100.0;
    slider(ui, name, &mut shown, -100.0..=100.0);
    *value = shown / 100.0;
}

pub fn texture(app: &mut PhotogonApp, ui: &mut Ui) {
    choose_texture(app, ui);
    let Some(b) = app.tools.brush_mut() else {
        return;
    };
    let t = &mut b.texture;
    ui.checkbox(&mut t.invert, "Invert texture");
    slider(ui, "Texture scale", &mut t.scale, 5.0..=1000.0);
    signed(ui, "Texture brightness", &mut t.brightness);
    signed(ui, "Texture contrast", &mut t.contrast);
    ui.separator();
    ui.checkbox(&mut t.each_tip, "Texture Each Tip")
        .on_hover_text("Each dab has the texture for itself, not the stroke as a whole");
    pick(ui, "Texture mode", &mut t.mode, &Meeting::ALL);
    percent(ui, "Texture depth", &mut t.depth);
    if t.each_tip {
        percent(ui, "Depth jitter", &mut t.depth_jitter);
        pick(ui, "Depth control", &mut t.depth_control, &Control::ALL);
        if t.depth_control != Control::Off {
            percent(ui, "Minimum depth", &mut t.depth_min);
        }
        if t.depth_control == Control::Fade {
            slider(ui, "Fade steps", &mut b.dynamics.fade_steps, 1.0..=1000.0);
        }
    }
}

pub fn dual(app: &mut PhotogonApp, ui: &mut Ui) {
    choose_second(app, ui);
    let Some(b) = app.tools.brush_mut() else {
        return;
    };
    let d = &mut b.dual;
    pick(ui, "Dual mode", &mut d.mode, &Meeting::DUAL);
    ui.checkbox(&mut d.flip, "Dual flip");
    slider(ui, "Dual size", &mut d.size, 1.0..=2000.0);
    percent(ui, "Dual hardness", &mut d.hardness);
    slider(ui, "Dual spacing", &mut d.spacing, 0.05..=10.0);
    slider(ui, "Dual scatter", &mut d.scatter, 0.0..=10.0);
    ui.checkbox(&mut d.both_axes, "Dual both axes");
    let mut count = f32::from(d.count);
    slider(ui, "Dual count", &mut count, 1.0..=16.0);
    d.count = count.round() as u8;
}

fn choose_texture(app: &mut PhotogonApp, ui: &mut Ui) {
    let mut chosen = None;
    let label = ui.label("Pattern");
    ComboBox::from_id_salt("brush-texture")
        .selected_text("Choose…")
        .show_ui(ui, |ui| {
            for (b, name) in Builtin::ALL {
                if ui.selectable_label(false, name).clicked() {
                    chosen = Some(PatternChoice::Builtin(b));
                }
            }
            for p in &app.patterns.saved {
                if ui.selectable_label(false, &p.name).clicked() {
                    chosen = Some(PatternChoice::Saved(p.name.clone()));
                }
            }
        })
        .response
        .labelled_by(label.id);
    let mask = chosen
        .and_then(|c| app.patterns.tile(&c))
        .and_then(|p| photogon_core::paint::texture_of(&p));
    if let Some(mask) = mask {
        app.tools.images.texture = Some(Arc::new(mask));
        if let Some(b) = app.tools.brush_mut() {
            b.texture.enabled = true;
        }
    }
}

fn choose_second(app: &mut PhotogonApp, ui: &mut Ui) {
    let picked = ScrollArea::vertical()
        .id_salt("second-tips")
        .max_height(120.0)
        .auto_shrink([false, true])
        .show(ui, |ui| brush_grid::show(app, ui, "second"))
        .inner;
    if let Some((preset, _)) = picked {
        app.tools.images.dual = preset.images.tip.clone();
        if let Some(b) = app.tools.brush_mut() {
            b.dual.enabled = true;
            b.dual.hardness = preset.settings.hardness;
        }
    }
    ui.separator();
}
