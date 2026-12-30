//! Blend mode, opacity and fill of the active layer.

use egui::{ComboBox, Ui};

use crate::app::PhotogonApp;
use crate::widgets::drop_number;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let Some(layer) = tab.doc.active_layer() else {
        ui.weak("No layer selected");
        return;
    };
    let id = layer.id;
    let is_group = layer.is_group();
    // The Background has no blend mode or opacity of its own.
    let background = layer.is_background();
    let mut mode = layer.props.blend;
    let mut percent = (layer.props.opacity * 100.0).round();

    ui.horizontal(|ui| {
        if background {
            ui.disable();
        }
        ComboBox::from_id_salt("blend-mode")
            .width((ui.available_width() - OPACITY - 8.0).clamp(80.0, 170.0))
            .selected_text(mode.label())
            .show_ui(ui, |ui| {
                crate::widgets::blend_modes(ui, &mut mode, is_group);
            })
            .response
            .on_hover_text("Blend mode");
        at_end(ui, OPACITY);
        if drop_number(ui, "Opacity:", &mut percent, 0.0..=100.0, "%").changed() {
            // One undo step per drag, however many frames it takes.
            tab.begin_gesture("Master Opacity Change");
            if let Some(l) = tab.doc.layer_mut(id) {
                l.props.opacity = percent / 100.0;
            }
        }
    });
    if mode != tab.doc.blend_of(id) {
        tab.edit("Blending Change", |doc| {
            if let Some(l) = doc.layer_mut(id) {
                l.props.blend = mode;
            }
        });
    }
}

/// The room the name, the number and the arrow of Opacity and Fill take.
const OPACITY: f32 = 130.0;
const FILL: f32 = 104.0;

/// Moves on so that something `wide` wide ends at the end of the row.
fn at_end(ui: &mut Ui, wide: f32) {
    let gap = ui.spacing().item_spacing.x;
    ui.add_space((ui.available_width() - wide - gap).max(0.0));
}

/// Fill, at the end of the row of locks: how solid the layer's own pixels
/// are, its effects aside.
pub fn fill(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let Some(layer) = tab.doc.active_layer() else {
        return;
    };
    let (id, background) = (layer.id, layer.is_background());
    at_end(ui, FILL);
    let mut percent = (layer.props.advanced.fill * 100.0).round();
    let changed = ui
        .add_enabled_ui(!background, |ui| {
            drop_number(ui, "Fill:", &mut percent, 0.0..=100.0, "%").changed()
        })
        .inner;
    if changed {
        tab.begin_gesture("Fill Opacity Change");
        if let Some(l) = tab.doc.layer_mut(id) {
            l.props.advanced.fill = percent / 100.0;
        }
    }
}
