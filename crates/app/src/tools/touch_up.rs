//! Blur, Sharpen, Smudge, Dodge, Burn and Sponge.

use egui::Ui;
use photogon_core::blend::BlendMode as M;
use photogon_core::paint::{BrushSettings, Carry, Effect, Smear, Stroke, StrokeKit, StrokeMode};
use photogon_core::paint::{Tonal, can_paint};

use super::bar::{Kind, brush, percent, pick};
use super::{Phase, Pointer, Tool};
use crate::app::PhotogonApp;

/// The modes Blur, Sharpen and Smudge offer.
const FOCUS_MODES: [(M, &str); 7] = [
    (M::Normal, "Normal"),
    (M::Darken, "Darken"),
    (M::Lighten, "Lighten"),
    (M::Hue, "Hue"),
    (M::Saturation, "Saturation"),
    (M::Color, "Color"),
    (M::Luminosity, "Luminosity"),
];

/// The effect a Blur, Sharpen, Dodge, Burn or Sponge stroke applies.
fn effect(app: &PhotogonApp) -> Option<Effect> {
    let o = &app.tools.options.touch;
    Some(match app.tools.current {
        Tool::Blur => Effect::Blur,
        Tool::Sharpen => Effect::Sharpen,
        Tool::Dodge => Effect::Dodge(o.range),
        Tool::Burn => Effect::Burn(o.range),
        Tool::Sponge => Effect::Sponge(o.saturate),
        _ => return None,
    })
}

/// The tick boxes that hold a tool back: Protect Detail, Protect Tones and
/// Vibrance.
fn gentle(app: &PhotogonApp) -> bool {
    let o = &app.tools.options.touch;
    match app.tools.current {
        Tool::Sharpen => o.protect_detail,
        Tool::Dodge | Tool::Burn => o.protect_tones,
        Tool::Sponge => o.vibrance,
        _ => false,
    }
}

/// How a Smudge stroke carries paint, and what it is loaded with.
fn carrying(app: &PhotogonApp) -> Option<(Carry, Option<[u8; 4]>)> {
    let o = &app.tools.options.touch;
    match app.tools.current {
        Tool::Smudge => Some((
            Carry::smudge(o.smudge_strength),
            o.finger_painting.then_some(app.foreground),
        )),
        _ => None,
    }
}

pub fn pointer(app: &mut PhotogonApp, p: Pointer) {
    let tool = app.tools.current;
    let label = tool.label();
    let Some(settings) = app.tools.options.touch.brush(tool) else {
        return;
    };
    let (shape, carry) = (effect(app), carrying(app));
    let (held_back, at) = (gentle(app), (p.x, p.y));
    let pen = p.held(&settings);
    let all = app.tools.options.touch.all_layers(tool).is_some_and(|b| *b);
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    match p.phase {
        Phase::Press => {
            if tab.mask_target().is_some() || tab.proof.aids.quick_mask {
                app.notice(format!("{label} works on pixels, not on masks."));
                return;
            }
            let Some(id) = tab.doc.active.filter(|&id| can_paint(&tab.doc, id)) else {
                app.cannot_paint(label);
                return;
            };
            tab.finish_gesture();
            tab.begin_gesture(tool.step());
            app.tools.seed = app.tools.seed.wrapping_add(1);
            let settings = BrushSettings {
                seed: app.tools.seed,
                ..settings
            };
            if let Some(effect) = shape {
                let seen = all.then(|| Box::new(tab.doc.clone()));
                let kit = StrokeKit {
                    images: app.tools.images.clone(),
                    pen: Some(pen),
                    zoom: tab.view.scale(),
                    seen,
                    gentle: held_back,
                    ..StrokeKit::default()
                };
                let mode = StrokeMode::Effect(effect);
                app.tools.stroke = Stroke::begin_with(&mut tab.doc, id, mode, settings, kit, at);
                if let Some(stroke) = &mut app.tools.stroke {
                    stroke.line_to_with(&mut tab.doc, at, pen);
                }
            } else if let Some((carry, load)) = carry {
                let doc = &mut tab.doc;
                let smear = Smear::begin_with(doc, id, settings, carry, load, at, all);
                app.tools.smear = smear;
            }
        }
        Phase::Drag => {
            if let Some(stroke) = &mut app.tools.stroke {
                stroke.line_to_with(&mut tab.doc, at, pen);
            }
            if let Some(smear) = &mut app.tools.smear {
                smear.line_to(&mut tab.doc, at);
            }
        }
        Phase::Release => {
            if let Some(mut stroke) = app.tools.stroke.take() {
                stroke.line_to_with(&mut tab.doc, at, pen);
                stroke.finish(&mut tab.doc);
            }
            if let Some(mut smear) = app.tools.smear.take() {
                smear.line_to(&mut tab.doc, at);
            }
            tab.finish_gesture();
        }
    }
}

pub fn bar(app: &mut PhotogonApp, ui: &mut Ui) {
    let tool = app.tools.current;
    let o = &mut app.tools.options.touch;
    let Some(settings) = o.brush_mut(tool) else {
        return;
    };
    let kind = match tool {
        Tool::Smudge => Kind::Smear,
        Tool::Dodge | Tool::Burn => Kind::Exposure,
        Tool::Sponge => Kind::Sponge,
        _ => Kind::Effect,
    };
    let modes = matches!(tool, Tool::Blur | Tool::Sharpen | Tool::Smudge);
    brush(ui, settings, kind);
    if modes {
        pick(ui, "Mode", &mut settings.blend, &FOCUS_MODES);
    }
    match tool {
        Tool::Dodge | Tool::Burn => {
            pick(ui, "Range", &mut o.range, &Tonal::ALL);
            ui.checkbox(&mut o.protect_tones, "Protect Tones");
        }
        Tool::Sponge => {
            let ways = [(false, "Desaturate"), (true, "Saturate")];
            pick(ui, "Mode", &mut o.saturate, &ways);
            ui.checkbox(&mut o.vibrance, "Vibrance");
        }
        Tool::Smudge => percent(ui, "Strength", &mut o.smudge_strength),
        _ => {}
    }
    if let Some(all) = o.all_layers(tool) {
        ui.checkbox(all, "Sample All Layers");
    }
    match tool {
        Tool::Sharpen => {
            ui.checkbox(&mut o.protect_detail, "Protect Detail");
        }
        Tool::Smudge => {
            ui.checkbox(&mut o.finger_painting, "Finger Painting");
        }
        _ => {}
    }
}
