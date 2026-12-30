//! The File menu, in Photoshop's order, with the list of recent files.

use egui::Ui;

use super::{item, items, named};
use crate::app::PhotogonApp;
use crate::commands::Command as C;
use crate::files::file_name;

pub fn file_menu(app: &mut PhotogonApp, ui: &mut Ui) {
    items(app, ui, &[C::New, C::Open, C::OpenAs, C::OpenAsSmart]);
    recent(app, ui);
    ui.separator();
    items(app, ui, &[C::CloseTab, C::CloseAll, C::CloseOthers]);
    items(app, ui, &[C::Save, C::SaveAs, C::SaveCopy, C::Revert]);
    ui.separator();
    ui.menu_button("Export", |ui| export(app, ui));
    items(app, ui, &[C::PlaceFile, C::PlaceLinked]);
    ui.separator();
    ui.menu_button("Automate", |ui| {
        items(app, ui, &[C::Batch, C::ImageProcessor]);
        ui.separator();
        items(app, ui, &[C::PdfPresentation, C::ContactSheet]);
        items(app, ui, &[C::CropPhotos, C::FitImage]);
        ui.separator();
        items(app, ui, &[C::MergeHdr, C::Photomerge]);
        ui.separator();
        ui.weak("Actions are in the Window menu.");
    });
    ui.menu_button("Scripts", |ui| {
        let clear = [C::DeleteEmpty, C::FlattenStyles, C::FlattenMasks];
        items(app, ui, &clear);
        ui.separator();
        items(app, ui, &[C::LayersToFiles, C::CompsToFiles, C::LoadStack]);
        ui.separator();
        item(app, ui, C::RunScript);
    });
    ui.menu_button("Import", |ui| {
        item(app, ui, C::ImportPresets);
        item(app, ui, C::ImportBrushes);
        item(app, ui, C::ExportBrushes);
        named(app, ui, C::DefineVariables, "Variable Data Sets…");
    });
    ui.separator();
    item(app, ui, C::FileInfo);
    ui.separator();
    item(app, ui, C::Print);
    ui.separator();
    item(app, ui, C::Quit);
}

fn export(app: &mut PhotogonApp, ui: &mut Ui) {
    let kind = app.settings.quick_export.kind.label();
    let kind = kind.split(" (").next().unwrap_or(kind);
    let quick = format!("Quick Export as {kind}");
    named(app, ui, C::QuickExport, &quick);
    item(app, ui, C::Export);
    ui.separator();
    item(app, ui, C::ExportPreferences);
    ui.separator();
    item(app, ui, C::SaveForWeb);
    ui.separator();
    items(
        app,
        ui,
        &[
            C::ExportArtboards,
            C::CompsToFiles,
            C::LayersToFiles,
            C::ExportSlices,
        ],
    );
    item(app, ui, C::ExportLookup);
}

fn recent(app: &mut PhotogonApp, ui: &mut Ui) {
    let any = !app.settings.recent.is_empty();
    ui.add_enabled_ui(any, |ui| {
        ui.menu_button("Open Recent", |ui| {
            for path in app.settings.recent.clone() {
                let entry = ui.button(file_name(&path));
                if entry.on_hover_text(path.display().to_string()).clicked() {
                    let ctx = ui.ctx().clone();
                    app.open_path(&ctx, path);
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Clear Recent File List").clicked() {
                app.settings.recent.clear();
                ui.close();
            }
        });
    });
}
