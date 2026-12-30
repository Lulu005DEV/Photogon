//! Menus of the panels about the document: Layers, Channels, Paths, History,
//! Layer Comps and Notes.

use egui::Ui;
use photogon_core::mode::plates_for;

use super::{PanelItem, entry};
use crate::app::PhotogonApp;
use crate::commands::Command as C;
use crate::dialogs::{Dialog, NameFor, PanelOptions, PathDialog};
use crate::menus::{item, items, named};
use crate::panels::{comps as comps_panel, notes as notes_panel};

pub fn layers(app: &mut PhotogonApp, ui: &mut Ui) {
    items(
        app,
        ui,
        &[C::NewLayerDialog, C::DuplicateLayer, C::DeleteLayer],
    );
    ui.separator();
    item(app, ui, C::TidyLayers);
    ui.separator();
    item(app, ui, C::NewGroupDialog);
    named(app, ui, C::GroupFromLayers, "New Group from Layers…");
    ui.separator();
    named(app, ui, C::LockAll, "Lock Layers");
    item(app, ui, C::ConvertToSmart);
    item(app, ui, C::BlendingOptions);
    let clipped = app
        .tab()
        .and_then(|t| t.doc.active_layer())
        .is_some_and(|l| l.props.clipped);
    let name = if clipped {
        "Release Clipping Mask"
    } else {
        "Create Clipping Mask"
    };
    named(app, ui, C::ToggleClipping, name);
    items(app, ui, &[C::LinkLayers, C::UnlinkLayers]);
    ui.separator();
    items(app, ui, &[C::MergeDown, C::MergeVisible, C::Flatten]);
    ui.separator();
    if entry(ui, true, "Panel Options…") {
        let prefs = app.settings.panels.clone();
        app.dialog = Some(Dialog::PanelOptions(PanelOptions::Layers(prefs)));
    }
}

pub fn channels(app: &mut PhotogonApp, ui: &mut Ui) {
    items(
        app,
        ui,
        &[
            C::ChannelNew,
            C::ChannelNewSpot,
            C::ChannelDuplicate,
            C::ChannelDelete,
        ],
    );
    ui.separator();
    items(app, ui, &[C::ChannelInvert, C::ChannelOptions]);
    ui.separator();
    items(app, ui, &[C::LoadSelection, C::SaveSelection]);
    ui.menu_button("Select by Channel", |ui| {
        named(app, ui, C::LoadLuminosity, "Luminosity");
        let doc = app.tab().map(|t| t.main_doc().info.mode.clone());
        let plates = doc.map_or_else(Vec::new, |m| plates_for(&m));
        let all = [
            C::LoadChannel1,
            C::LoadChannel2,
            C::LoadChannel3,
            C::LoadChannel4,
        ];
        for (plate, command) in plates.iter().zip(all) {
            named(app, ui, command, plate.label());
        }
    });
}

fn panel_items(app: &mut PhotogonApp, ui: &mut Ui, list: &[PanelItem]) {
    for item in list {
        if entry(ui, item.enabled(app), item.label()) {
            item.run(app);
        }
    }
}

pub fn paths(app: &mut PhotogonApp, ui: &mut Ui) {
    use PanelItem as P;
    panel_items(app, ui, &[P::NewPath, P::DuplicatePath, P::DeletePath]);
    ui.separator();
    panel_items(
        app,
        ui,
        &[
            P::MakeWorkPath,
            P::MakeSelection,
            P::FillPath,
            P::StrokePath,
            P::MakeVectorMask,
            P::MakeShapeLayer,
        ],
    );
    ui.separator();
    clipping_path(app, ui);
    item(app, ui, C::DefineCustomShape);
}

/// Offered for saved paths only, not for the Work Path.
fn clipping_path(app: &mut PhotogonApp, ui: &mut Ui) {
    let paths = app.tab().map_or(&[][..], |t| &t.doc.paths);
    let saved = paths.iter().enumerate().filter(|(_, p)| !p.work);
    let names: Vec<_> = saved.map(|(i, p)| (i, p.name.clone())).collect();
    let now = paths
        .iter()
        .enumerate()
        .find_map(|(i, p)| Some((i, p.clipping?)));
    let first = names.first().map(|n| n.0);
    if entry(ui, first.is_some(), "Clipping Path…") {
        app.dialog = Some(Dialog::Path(PathDialog::Clipping {
            names,
            chosen: now.map(|n| n.0).or(first),
            flatness: now.map_or(0.0, |n| n.1),
        }));
    }
}

pub fn history(app: &mut PhotogonApp, ui: &mut Ui) {
    named(app, ui, C::Redo, "Step Forward");
    named(app, ui, C::Undo, "Step Backward");
    ui.separator();
    item(app, ui, C::NewSnapshot);
    let names: Vec<String> = app
        .tab()
        .map(|t| t.snapshots.iter().map(|s| s.name.clone()).collect())
        .unwrap_or_default();
    if let Some(i) = super::pick(ui, "Delete Snapshot", &names)
        && let Some(tab) = app.tab_mut()
    {
        tab.delete_snapshot(i);
    }
    ui.separator();
    if entry(ui, true, "History Options…") {
        app.open_preferences(crate::dialogs::PrefsPage::Performance);
    }
}

pub fn comps(app: &mut PhotogonApp, ui: &mut Ui) {
    let chosen = comps_panel::chosen(app);
    panel_items(app, ui, &[PanelItem::NewComp]);
    if entry(ui, chosen.is_some(), "Update Layer Comp")
        && let (Some((id, _)), Some(tab)) = (chosen, app.tab_mut())
    {
        tab.edit("Update Layer Comp", |doc| doc.update_comp(id));
    }
    if entry(ui, chosen.is_some(), "Rename Layer Comp…")
        && let Some((id, at)) = chosen
    {
        let name = app.tab().map(|t| t.doc.extras.comps[at].name.clone());
        app.ask_name(NameFor::RenameComp(id), &name.unwrap_or_default());
    }
    if entry(ui, chosen.is_some(), "Delete Layer Comp")
        && let (Some((id, _)), Some(tab)) = (chosen, app.tab_mut())
    {
        tab.edit("Delete Layer Comp", |doc| doc.remove_comp(id));
        app.layer_panel.comps.selected = None;
    }
    ui.separator();
    if entry(ui, chosen.is_some(), "Apply Layer Comp") {
        comps_panel::step(app, 0);
    }
    panel_items(app, ui, &[PanelItem::NextComp, PanelItem::PreviousComp]);
}

pub fn notes(app: &mut PhotogonApp, ui: &mut Ui) {
    let count = app.tab().map_or(0, |t| t.doc.extras.marks.notes.len());
    if entry(ui, count > 0, "Delete Note") {
        notes_panel::delete(app);
    }
    if entry(ui, count > 0, "Delete All Notes") {
        notes_panel::delete_all(app);
    }
}
