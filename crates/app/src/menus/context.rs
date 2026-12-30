//! Right-click menus for the canvas and for document tabs. The Layers panel's
//! menu is the Layer menu (see `layer.rs`).

use egui::Ui;

use super::items;
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::panels::PanelItem;

pub fn canvas_menu(app: &mut PhotogonApp, ui: &mut Ui) {
    use Command as C;
    items(
        app,
        ui,
        &[C::SelectAll, C::Deselect, C::Reselect, C::InvertSelection],
    );
    ui.menu_button("Modify Selection", |ui| {
        super::select::modify(app, ui);
    });
    ui.separator();
    items(app, ui, &[C::Cut, C::Copy, C::Paste, C::Clear]);
    items(app, ui, &[C::LayerViaCopy, C::LayerViaCut]);
    items(app, ui, &[C::FillForeground, C::FillBackground]);
    ui.separator();
    let work = PanelItem::MakeWorkPath;
    if ui
        .add_enabled(work.enabled(app), egui::Button::new(work.label()))
        .clicked()
    {
        work.run(app);
        ui.close();
    }
    items(app, ui, &[C::FreeTransform, C::CropToSelection]);
}

/// The menu of the empty area round the picture.
pub fn beside_menu(app: &mut PhotogonApp, ui: &mut Ui) {
    super::gutter(ui);
    let on = app.settings.look.task_bar;
    super::toggle(app, ui, Command::ContextTaskBar, on, "");
}

/// The menu of the tab at `index`, which is the current tab by now.
pub fn tab_menu(app: &mut PhotogonApp, ui: &mut Ui, index: usize) {
    use Command as C;
    items(app, ui, &[C::Save, C::SaveAs, C::SaveCopy, C::Revert]);
    ui.separator();
    items(app, ui, &[C::CloseTab, C::CloseOthers, C::CloseAll]);
    ui.separator();
    items(app, ui, &[C::MoveTabLeft, C::MoveTabRight]);
    items(app, ui, &[C::TabToWindow, C::TabToMain]);
    let path = app.tabs.get(index).and_then(|t| t.path.clone());
    if let Some(path) = path {
        ui.separator();
        if ui.button("Copy File Path").clicked() {
            ui.ctx().copy_text(path.display().to_string());
            ui.close();
        }
    }
}
