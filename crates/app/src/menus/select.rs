//! The Select menu.

use egui::Ui;

use super::{items, named, toggle};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::models::helps;

const BASIC_NOTE: &str = "Basic: classical image processing (color, edges, sharpness), no trained model. It will miss on difficult pictures. Preferences, Image Processing, has models that do it better.";

/// Border, Smooth, Expand, Contract and Feather.
pub fn modify(app: &mut PhotogonApp, ui: &mut Ui) {
    use Command as C;
    items(
        app,
        ui,
        &[
            C::SelectBorder,
            C::SelectSmooth,
            C::Expand,
            C::Contract,
            C::Feather,
        ],
    );
}

pub fn select_menu(app: &mut PhotogonApp, ui: &mut Ui) {
    super::gutter(ui);
    use Command as C;
    items(
        app,
        ui,
        &[C::SelectAll, C::Deselect, C::Reselect, C::InvertSelection],
    );
    ui.separator();
    named(app, ui, C::SelectAllLayers, "All Layers");
    items(app, ui, &[C::DeselectLayers, C::FindLayers]);
    let isolated = app.layer_panel.filter.only.is_some();
    let tip = "Lists only the layers picked now in the Layers panel. Choose it again to see all.";
    toggle(app, ui, C::IsolateLayers, isolated, tip);
    ui.separator();
    items(app, ui, &[C::ColourRange, C::FocusArea]);
    for command in [C::SelectSubject, C::SelectSky, C::RemoveBackground] {
        let model = helps(command).filter(|m| app.model(*m).is_some());
        let by_model = model.map(|m| format!("Found by the model {}.", m.about().name));
        toggle(
            app,
            ui,
            command,
            false,
            by_model.as_deref().unwrap_or(BASIC_NOTE),
        );
    }
    ui.separator();
    items(app, ui, &[C::SelectAndMask]);
    ui.menu_button("Modify", |ui| modify(app, ui));
    items(app, ui, &[C::SelectGrow, C::SelectSimilar]);
    ui.separator();
    items(
        app,
        ui,
        &[C::TransformSelectionHandles, C::TransformSelection],
    );
    ui.separator();
    let on = app.tab().is_some_and(|t| t.proof.aids.quick_mask);
    toggle(
        app,
        ui,
        C::QuickMask,
        on,
        "Paint the selection with the brush: black protects, white selects.",
    );
    ui.separator();
    items(
        app,
        ui,
        &[C::SelectOpaque, C::LoadSelection, C::SaveSelection],
    );
}
