//! The right-click menu of a smart filter.

use egui::Ui;
use photogon_core::LayerId;
use photogon_core::doc::SmartFilter;

use crate::app::PhotogonApp;
use crate::commands::smart::has_settings;
use crate::dialogs::{Dialog, FilterBlend};

pub(super) fn open_blend(app: &mut PhotogonApp, id: LayerId, i: usize) {
    if let Some(d) = FilterBlend::start(app, id, i) {
        app.dialog = Some(Dialog::FilterBlend(d));
    }
}

pub(super) fn change(
    app: &mut PhotogonApp,
    id: LayerId,
    label: &str,
    f: impl FnOnce(&mut Vec<SmartFilter>),
) {
    if let Some(tab) = app.tab_mut() {
        tab.edit(label, |doc| doc.edit_smart_filters(id, f));
    }
}

pub(super) fn menu(
    app: &mut PhotogonApp,
    ui: &mut Ui,
    id: LayerId,
    of: Option<(usize, &SmartFilter)>,
) {
    let ctx = ui.ctx().clone();
    if let Some((i, f)) = of {
        let settings = egui::Button::new("Edit Smart Filter…");
        if ui.add_enabled(has_settings(&f.work), settings).clicked() {
            app.edit_smart_filter(&ctx, id, i);
        }
        if ui.button("Edit Smart Filter Blending Options…").clicked() {
            open_blend(app, id, i);
        }
        let switch = if f.enabled {
            "Disable Smart Filter"
        } else {
            "Enable Smart Filter"
        };
        if ui.button(switch).clicked() {
            change(app, id, switch, |list| list[i].enabled = !list[i].enabled);
        }
        if ui.button("Delete Smart Filter").clicked() {
            change(app, id, "Delete Smart Filter", |list| {
                list.remove(i);
            });
        }
        ui.separator();
    }
    crate::menus::smart_filter(app, ui);
}
