//! The Edit menu.

use egui::Ui;

use super::{item, items, named};
use crate::app::PhotogonApp;
use crate::commands::Command as C;

pub fn edit_menu(app: &mut PhotogonApp, ui: &mut Ui) {
    items(app, ui, &[C::Undo, C::Redo, C::ToggleLastState]);
    ui.separator();
    item(app, ui, C::Fade);
    ui.separator();
    items(app, ui, &[C::Cut, C::Copy, C::CopyMerged, C::Paste]);
    ui.menu_button("Paste Special", |ui| {
        items(app, ui, &[C::PasteInPlace, C::PasteInto, C::PasteOutside]);
    });
    item(app, ui, C::Clear);
    ui.separator();
    let words = [C::CommandSearch, C::CheckSpelling, C::FindReplaceText];
    items(app, ui, &words);
    ui.separator();
    items(app, ui, &[C::FillDialog, C::StrokeDialog]);
    let plain = [C::FillForeground, C::FillBackground, C::FillHistory];
    items(app, ui, &plain);
    item(app, ui, C::ContentAwareFill);
    ui.separator();
    items(
        app,
        ui,
        &[C::ContentAwareScale, C::PuppetWarp, C::PerspectiveWarp],
    );
    let whole = crate::transforming::path::name(app);
    named(app, ui, C::FreeTransform, whole);
    let words = match whole {
        "Free Transform" => "Transform",
        "Free Transform Path" => "Transform Path",
        _ => "Transform Points",
    };
    item(app, ui, C::FreeTransformCopy);
    ui.menu_button(words, |ui| transforms(app, ui));
    items(app, ui, &[C::AutoAlign, C::AutoBlend, C::SkyReplacement]);
    ui.separator();
    items(
        app,
        ui,
        &[
            C::DefineBrushTip,
            C::DefinePattern,
            C::DefineCustomShape,
            C::AddPattern,
            C::NewPatternTile,
        ],
    );
    ui.menu_button("Purge", |ui| {
        named(app, ui, C::PurgeClipboard, "Clipboard");
        named(app, ui, C::PurgeHistories, "Histories…");
        named(app, ui, C::PurgeAll, "All…");
    });
    ui.separator();
    let profiles = [C::ColorSettings, C::AssignProfile, C::ConvertProfile];
    items(app, ui, &profiles);
    ui.separator();
    item(app, ui, C::ShortcutList);
    named(app, ui, C::CustomizeMenus, "Menus…");
    named(app, ui, C::EditToolbar, "Toolbar…");
    ui.separator();
    item(app, ui, C::Preferences);
}

fn transforms(app: &mut PhotogonApp, ui: &mut Ui) {
    items(app, ui, &[C::TransformAgain, C::TransformAgainCopy]);
    ui.separator();
    items(
        app,
        ui,
        &[
            C::TransformScale,
            C::TransformRotate,
            C::TransformSkew,
            C::TransformDistort,
            C::TransformPerspective,
            C::TransformWarp,
        ],
    );
    ui.separator();
    items(
        app,
        ui,
        &[
            C::LayerHalfTurn,
            C::LayerClockwise,
            C::LayerCounterClockwise,
        ],
    );
    ui.separator();
    items(app, ui, &[C::LayerFlipHorizontal, C::LayerFlipVertical]);
}
