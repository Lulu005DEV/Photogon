//! Mask, adjustment and style settings of the active layer.

use egui::{CollapsingHeader, Ui};
use photogon_core::LayerKind;

use super::{advanced, artboard_controls, fill_controls, smart_controls};
use crate::app::PhotogonApp;
use crate::commands::Command;

fn command_button(app: &mut PhotogonApp, ui: &mut Ui, label: &str, command: Command) {
    let enabled = command.enabled(app);
    if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
        let ctx = ui.ctx().clone();
        app.run(&ctx, command);
    }
}

pub(super) fn mask(app: &mut PhotogonApp, ui: &mut Ui) {
    raster_mask(app, ui);
    super::mask_controls::vector(app, ui);
}

fn raster_mask(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let Some(layer) = tab.doc.active_layer().filter(|l| l.mask.is_some()) else {
        return;
    };
    let (id, mut on) = (layer.id, !layer.props.mask_disabled);
    // A choice only where the layer also has pixels to paint on.
    let choice = !matches!(
        layer.props.kind,
        LayerKind::Adjustment(_) | LayerKind::Group { .. }
    );
    let mut editing = tab.mask_target() == Some(id);
    ui.separator();
    ui.horizontal(|ui| {
        ui.weak("Mask");
        if ui.checkbox(&mut on, "Enabled").changed() {
            tab.edit("Toggle Mask", |doc| {
                if let Some(l) = doc.layer_mut(id) {
                    l.props.mask_disabled = !on;
                }
            });
        }
        if choice && ui.checkbox(&mut editing, "Paint on mask").changed() {
            tab.mask_of = None;
            if editing {
                tab.paint_mask(id);
            }
        }
    });
    ui.horizontal(|ui| {
        command_button(app, ui, "Invert", Command::MaskInvert);
        command_button(app, ui, "Apply", Command::MaskApply);
        command_button(app, ui, "Delete mask", Command::MaskDelete);
    });
    super::mask_controls::show(app, ui);
}

/// Settings stored on the layer are edited in place; a drag is one undo step.
fn settings(app: &mut PhotogonApp, ui: &mut Ui) {
    smart_controls::show(app, ui);
    artboard_controls::show(app, ui);
    let mut blend_channel = app.layer_panel.blend_channel;
    let (fg, bg) = (app.foreground, app.background);
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let Some(layer) = tab.doc.active_layer() else {
        return;
    };
    let (id, before) = (layer.id, layer.props.clone());
    let library = tab.doc.extras.patterns.clone();
    let mut props = before.clone();
    match &mut props.kind {
        LayerKind::Fill(fill) => {
            ui.separator();
            fill_controls::controls(ui, fill, &library, fg, bg);
            advanced_section(ui, &mut props, &mut blend_channel, false, id);
        }
        LayerKind::Group { .. } => {
            ui.separator();
            let through = props.blend == photogon_core::blend::BlendMode::PassThrough;
            advanced_section(ui, &mut props, &mut blend_channel, through, id);
        }
        _ => {
            ui.separator();
            advanced_section(ui, &mut props, &mut blend_channel, false, id);
        }
    }
    if props != before {
        tab.begin_gesture("Layer Settings");
        if let Some(l) = tab.doc.layer_mut(id) {
            l.props = props;
        }
    }
    app.layer_panel.blend_channel = blend_channel;
}

fn advanced_section(
    ui: &mut Ui,
    props: &mut photogon_core::doc::LayerProps,
    channel: &mut usize,
    pass_through: bool,
    id: photogon_core::LayerId,
) {
    CollapsingHeader::new("Advanced blending")
        .id_salt(("advanced", id.0))
        .show(ui, |ui| {
            advanced::controls(ui, &mut props.advanced, channel, pass_through);
        });
}

/// One line about the layer's style and the way into the Layer Style window.
fn style_line(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(layer) = app.tab().and_then(|t| t.doc.active_layer()) else {
        return;
    };
    let count = layer.props.effects.count();
    ui.separator();
    ui.horizontal(|ui| {
        ui.weak("Style");
        match count {
            0 => ui.weak("none"),
            1 => ui.label("1 effect"),
            n => ui.label(format!("{n} effects")),
        };
        command_button(app, ui, "Layer Style…", Command::LayerStyle);
    });
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    style_line(app, ui);
    settings(app, ui);
}
