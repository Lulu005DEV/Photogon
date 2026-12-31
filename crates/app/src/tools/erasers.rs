//! The options bars of the erasers, the Magic Eraser and Color Replacement.

use egui::{Context, Ui};
use photogon_core::blend::BlendMode;
use photogon_core::color::to_f32;
use photogon_core::paint::{Limits, Sampling, Similar, magic_erase};

use super::bar::{Kind, brush, percent, pick};
use super::eraser_options::EraserMode;
use super::{Phase, Pointer, Tool};
use crate::app::PhotogonApp;

/// The colour limit of the tool in use, if it has one.
pub fn limit(app: &PhotogonApp) -> Option<Similar> {
    let o = &app.tools.options.erasers;
    let swatch = to_f32(app.background);
    match app.tools.current {
        Tool::BackgroundEraser => Some(Similar {
            tolerance: o.background_tolerance,
            sampling: o.background_sampling,
            limits: o.background_limits,
            swatch,
            protect: o.protect_foreground.then(|| to_f32(app.foreground)),
        }),
        Tool::ColorReplace => Some(Similar {
            tolerance: o.replace_tolerance,
            sampling: o.replace_sampling,
            limits: o.replace_limits,
            swatch,
            protect: None,
        }),
        _ => None,
    }
}

/// Magic Eraser: one click clears the pixels like the one clicked.
pub fn magic(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    if p.phase != Phase::Press {
        return;
    }
    let seed = (p.x.floor() as i32, p.y.floor() as i32);
    let o = &app.tools.options.erasers;
    let (settings, opacity, soft) = (o.magic, o.magic_opacity, o.magic_anti_alias);
    let masked = |t: &crate::session::Tab| t.mask_target().is_some() || t.proof.aids.quick_mask;
    if app.tab().is_some_and(masked) {
        app.notice("The Magic Eraser works on pixels, not on masks.");
        return;
    }
    app.edit_job(ctx, "Magic Eraser", move |doc| {
        doc.active.is_some_and(|id| {
            // Erasing to transparency needs an ordinary layer.
            if doc.is_background(id) {
                doc.layer_from_background("Layer 0");
            }
            magic_erase(doc, id, seed, opacity, soft, settings)
        })
    });
}

/// Where the color comes from, which pixels like it are touched, and how
/// far from it still counts.
fn like(ui: &mut Ui, sampling: &mut Sampling, limits: &mut Limits, tolerance: &mut f32) {
    pick(ui, "Sampling", sampling, &Sampling::ALL);
    pick(ui, "Limits", limits, &Limits::ALL);
    percent(ui, "Tolerance", tolerance);
}

/// The Eraser itself. The Block has nothing to set but its history.
pub fn bar(app: &mut PhotogonApp, ui: &mut Ui) {
    let o = &mut app.tools.options;
    pick(ui, "Mode", &mut o.erasers.mode, &EraserMode::ALL);
    match o.erasers.mode {
        EraserMode::Brush => brush(ui, &mut o.eraser, Kind::Eraser),
        EraserMode::Pencil => brush(ui, &mut o.eraser, Kind::Pencil),
        EraserMode::Block => {}
    }
    let source = app.tab().map_or_else(String::new, |t| t.source_name());
    ui.checkbox(
        &mut app.tools.options.erasers.to_history,
        "Erase to History",
    )
    .on_hover_text(format!(
        "Brings back what was there in the state marked in History ({source})"
    ));
}

pub fn background(app: &mut PhotogonApp, ui: &mut Ui) {
    let o = &mut app.tools.options.erasers;
    brush(ui, &mut o.background, Kind::Smear);
    like(
        ui,
        &mut o.background_sampling,
        &mut o.background_limits,
        &mut o.background_tolerance,
    );
    ui.checkbox(&mut o.protect_foreground, "Protect Foreground Color")
        .on_hover_text("Pixels closer to the foreground color than to the sampled one stay");
}

pub fn replace(app: &mut PhotogonApp, ui: &mut Ui) {
    let o = &mut app.tools.options.erasers;
    brush(ui, &mut o.replace, Kind::Smear);
    let modes = [
        (BlendMode::Hue, "Hue"),
        (BlendMode::Saturation, "Saturation"),
        (BlendMode::Color, "Color"),
        (BlendMode::Luminosity, "Luminosity"),
    ];
    pick(ui, "Mode", &mut o.replace_mode, &modes);
    like(
        ui,
        &mut o.replace_sampling,
        &mut o.replace_limits,
        &mut o.replace_tolerance,
    );
    ui.checkbox(&mut o.replace_anti_alias, "Anti-alias");
}

pub fn magic_bar(app: &mut PhotogonApp, ui: &mut Ui) {
    let o = &mut app.tools.options.erasers;
    let label = ui.label("Tolerance");
    ui.add(egui::DragValue::new(&mut o.magic.tolerance))
        .labelled_by(label.id);
    ui.checkbox(&mut o.magic.contiguous, "Contiguous");
    ui.checkbox(&mut o.magic.all_layers, "All layers");
    ui.checkbox(&mut o.magic_anti_alias, "Anti-alias");
    percent(ui, "Opacity", &mut o.magic_opacity);
}
