//! Density, feather, linking and the red overlay of the active layer's mask.

use crate::widgets::Slider;
use egui::Ui;
use photogon_core::doc::MAX_FEATHER;

use crate::app::PhotogonApp;

/// Density in percent and Feather in pixels. True when one was changed.
fn sliders(ui: &mut Ui, density: &mut f32, feather: &mut f32) -> bool {
    let solid = Slider::new(density, 0.0..=100.0)
        .suffix("%")
        .max_decimals(0)
        .text("Density");
    let soft = Slider::new(feather, 0.0..=MAX_FEATHER)
        .suffix(" px")
        .max_decimals(1)
        .text("Feather");
    ui.add(solid).changed() | ui.add(soft).changed()
}

/// The same two for the vector mask of the active layer.
pub fn vector(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let layer = tab.doc.active_layer();
    let Some((id, mask)) = layer.and_then(|l| Some((l.id, l.props.vector_mask.as_ref()?))) else {
        return;
    };
    let (mut density, mut feather) = (mask.density * 100.0, mask.feather);
    ui.strong("Vector Mask");
    let changed = ui
        .push_id("vector-mask", |ui| sliders(ui, &mut density, &mut feather))
        .inner;
    if changed {
        tab.begin_gesture("Mask Settings");
        let mask = tab
            .doc
            .layer_mut(id)
            .and_then(|l| l.props.vector_mask.as_mut());
        if let Some(mask) = mask {
            mask.density = (density / 100.0).clamp(0.0, 1.0);
            mask.feather = feather.clamp(0.0, MAX_FEATHER);
        }
    }
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let Some(layer) = tab.doc.active_layer().filter(|l| l.mask.is_some()) else {
        return;
    };
    let id = layer.id;
    let mut density = layer.props.mask_density * 100.0;
    let mut feather = layer.props.mask_feather;
    let mut linked = !layer.props.mask_unlinked;
    let mut overlay = tab.proof.aids.mask_overlay == Some(id);
    let changed = sliders(ui, &mut density, &mut feather);
    // A slider drag is one undo step, closed when the button is released.
    if changed {
        tab.begin_gesture("Mask Settings");
        if let Some(l) = tab.doc.layer_mut(id) {
            l.props.mask_density = (density / 100.0).clamp(0.0, 1.0);
            l.props.mask_feather = feather.clamp(0.0, MAX_FEATHER);
        }
    }
    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut linked, "Linked to layer")
            .on_hover_text("Unlinked, the mask stays put when the layer is moved.")
            .changed()
        {
            tab.edit("Link Mask", |doc| {
                if let Some(l) = doc.layer_mut(id) {
                    l.props.mask_unlinked = !linked;
                }
            });
        }
        if ui
            .checkbox(&mut overlay, "Red overlay")
            .on_hover_text("Shows what the mask hides as a red wash. The view only.")
            .changed()
        {
            tab.proof.aids.mask_overlay = overlay.then_some(id);
        }
    });
}
