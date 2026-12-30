//! Details of the document and the active layer.

use egui::{Grid, Ui};
use photogon_core::LayerKind;

use super::{layer_props, text_path, vector};
use crate::app::PhotogonApp;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    if super::adjusting::show(app, ui) {
        return;
    }
    let Some(tab) = app.tab() else {
        ui.weak("No document");
        return;
    };
    let layer = tab.doc.active_layer();
    // With the mask chosen its settings come first: the Masks page. A fill
    // otherwise shows its own settings first.
    let on_mask = tab.mask_target().is_some() && tab.mask_of == tab.doc.active;
    let own_first = layer.is_some_and(|l| matches!(l.props.kind, LayerKind::Fill(_)));
    Grid::new("properties").num_columns(2).show(ui, |ui| {
        ui.weak("Canvas");
        ui.label(format!("{} × {} px", tab.doc.width, tab.doc.height));
        ui.end_row();
        if let Some(layer) = layer {
            ui.weak("Layer");
            ui.label(&layer.props.name);
            ui.end_row();
            // The transform boxes below say where the others are.
            let b = layer.pixel_bounds();
            if !b.is_empty() && layer.locks().position {
                ui.weak("Content");
                ui.label(format!("{} × {} at {}, {}", b.w, b.h, b.x, b.y));
                ui.end_row();
            }
        }
    });
    if on_mask {
        layer_props::mask(app, ui);
    }
    super::transform_props::show(app, ui);
    vector::show(app, ui);
    if !on_mask && !own_first {
        layer_props::mask(app, ui);
    }
    layer_props::show(app, ui);
    if !on_mask && own_first {
        layer_props::mask(app, ui);
    }
    text_path::show(app, ui);
    super::quick_actions::show(app, ui);
}
