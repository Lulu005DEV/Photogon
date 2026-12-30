//! Layer > Smart Objects and Layer > Smart Filter.

use egui::Ui;
use photogon_core::LayerKind;
use photogon_core::doc::SmartSpec;

use super::{item, items, named};
use crate::app::PhotogonApp;
use crate::commands::Command as C;

/// The original can be another file: replaced, or with a linked one, linked
/// to another file.
fn replace(app: &mut PhotogonApp, ui: &mut Ui) {
    let label = if crate::files::linked::is_linked(app) {
        "Relink to File…"
    } else {
        "Replace Contents…"
    };
    named(app, ui, C::ReplaceContents, label);
}

pub(super) fn smart_objects(app: &mut PhotogonApp, ui: &mut Ui) {
    items(app, ui, &[C::ConvertToSmart, C::SmartViaCopy]);
    ui.separator();
    item(app, ui, C::ResetTransform);
    ui.separator();
    items(app, ui, &[C::EditContents, C::ExportContents]);
    replace(app, ui);
    ui.separator();
    items(
        app,
        ui,
        &[C::UpdateLinked, C::EmbedLinked, C::EmbedAllLinked],
    );
    ui.separator();
    item(app, ui, C::ConvertToLayers);
    named(app, ui, C::Rasterize, "Rasterize");
}

/// The part of a layer's right-click menu about a smart object.
pub(super) fn context(app: &mut PhotogonApp, ui: &mut Ui) {
    items(app, ui, &[C::EditContents, C::ExportContents]);
    replace(app, ui);
    items(app, ui, &[C::ResetTransform, C::ConvertToLayers]);
    ui.separator();
}

fn spec(app: &PhotogonApp) -> Option<&SmartSpec> {
    match &app.tab()?.doc.active_layer()?.props.kind {
        LayerKind::Smart(s) => Some(s),
        _ => None,
    }
}

pub fn smart_filter(app: &mut PhotogonApp, ui: &mut Ui) {
    let facts = spec(app).map(|s| {
        let mask = &s.filter_mask;
        (s.filters_off, mask.plane.is_some(), mask.off)
    });
    let (off, masked, mask_off) = facts.unwrap_or_default();
    let words = |on: bool, a, b| if on { a } else { b };
    let all = words(off, "Enable Smart Filters", "Disable Smart Filters");
    named(app, ui, C::SmartFiltersToggle, all);
    ui.separator();
    let mask = words(masked, "Delete Filter Mask", "Add Filter Mask");
    named(app, ui, C::FilterMaskAdd, mask);
    let switch = words(mask_off, "Enable Filter Mask", "Disable Filter Mask");
    named(app, ui, C::FilterMaskToggle, switch);
    ui.separator();
    item(app, ui, C::SmartFiltersClear);
}
