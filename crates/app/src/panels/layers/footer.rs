//! The row of buttons under the layer list, in Photoshop's order. Layers,
//! masks and styles can be dropped on some of them.

use egui::{DragAndDrop, Response, StrokeKind, Ui};

use super::drag::{LayerDrag, MaskDrag, StyleDrag};
use super::drop::take_style;
use super::smart_drag::{self, FilterDrag};
use crate::app::PhotogonApp;
use crate::commands::Command as C;
use crate::icons::{self, Icon};
use crate::panels::dock::to_the_right;
use crate::theme;

const SIDE: f32 = 26.0;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        // The buttons sit at the right, as in Photoshop.
        to_the_right(ui, 7, SIDE);
        link(app, ui);
        style(app, ui);
        mask(app, ui);
        fill_or_adjustment(app, ui);
        group(app, ui);
        new_layer(app, ui);
        bin(app, ui);
    });
}

fn button(ui: &mut Ui, on: bool, icon: Icon, tip: &str) -> Response {
    ui.add_enabled_ui(on, |ui| icons::button(ui, icon, tip, false, SIDE))
        .inner
}

fn run(app: &mut PhotogonApp, ui: &Ui, command: C) {
    let ctx = ui.ctx().clone();
    app.run(&ctx, command);
}

fn link(app: &mut PhotogonApp, ui: &mut Ui) {
    // The button unlinks when the selection already has links.
    let command = if C::UnlinkLayers.enabled(app) {
        C::UnlinkLayers
    } else {
        C::LinkLayers
    };
    if button(ui, command.enabled(app), Icon::Link, command.label()).clicked() {
        run(app, ui, command);
    }
}

fn style(app: &mut PhotogonApp, ui: &mut Ui) {
    let button = button(
        ui,
        C::LayerStyle.enabled(app),
        Icon::Effects,
        "Add a Layer Style",
    );
    egui::Popup::menu(&button).show(|ui| crate::menus::style_menu(app, ui));
}

/// Click reveals all, or the selection; Alt+click hides instead. A layer that
/// has a mask gets a vector mask, as in Photoshop.
fn mask(app: &mut PhotogonApp, ui: &mut Ui) {
    let layer = app.tab().and_then(|t| t.doc.active_layer());
    let masked = layer.is_some_and(|l| l.mask.is_some());
    let selected = app.tab().is_some_and(|t| t.doc.selection.is_some());
    let vector = masked || ui.input(|i| i.modifiers.command);
    let hide = ui.input(|i| i.modifiers.alt);
    let command = match (vector, selected, hide) {
        (true, _, false) => C::VectorMaskReveal,
        (true, _, true) => C::VectorMaskHide,
        (_, true, false) => C::MaskRevealSelection,
        (_, true, true) => C::MaskHideSelection,
        (_, false, false) => C::MaskRevealAll,
        (_, false, true) => C::MaskHideAll,
    };
    let tip = if masked {
        "Add Vector Mask"
    } else {
        "Add Layer Mask"
    };
    if button(ui, command.enabled(app), Icon::Mask, tip).clicked() {
        run(app, ui, command);
    }
}

fn fill_or_adjustment(app: &mut PhotogonApp, ui: &mut Ui) {
    let tip = "New Fill or Adjustment Layer";
    let button = button(ui, app.preview.is_none(), Icon::Adjust, tip);
    egui::Popup::menu(&button).show(|ui| {
        crate::menus::fill_layers(app, ui);
        ui.separator();
        crate::menus::adjustment_layers(app, ui);
    });
}

/// With several layers picked it groups them; with one it makes an empty
/// group above it.
fn group(app: &mut PhotogonApp, ui: &mut Ui) {
    let many = app.tab().is_some_and(|t| t.targets().len() > 1);
    let command = if many { C::GroupLayers } else { C::NewGroup };
    let button = button(ui, command.enabled(app), Icon::Folder, "New Group");
    if button.clicked() {
        run(app, ui, command);
    }
    if let Some(drag) = dropped::<LayerDrag>(ui, &button)
        && let Some(ids) = drag.own(app)
        && let Some(tab) = app.tab_mut()
    {
        tab.edit("Group Layers", |doc| doc.group_layers(ids));
    }
}

fn new_layer(app: &mut PhotogonApp, ui: &mut Ui) {
    let button = button(ui, C::NewLayer.enabled(app), Icon::Plus, "New Layer");
    let button = button.on_hover_text(crate::settings::keys(
        "Alt-click asks for its name and settings, Ctrl-click adds it below\n\
         Drop a layer here to duplicate it",
    ));
    if button.clicked() {
        let held = ui.input(|i| i.modifiers);
        if held.alt {
            run(app, ui, C::NewLayerDialog);
        } else if held.command {
            app.new_layer_below();
        } else {
            run(app, ui, C::NewLayer);
        }
    }
    let asks = ui.input(|i| i.modifiers.alt);
    if let Some(drag) = dropped::<LayerDrag>(ui, &button)
        && let Some(ids) = drag.own(app)
        && let Some(tab) = app.tab_mut()
    {
        if asks {
            // With Alt held it asks for a name and another picture.
            tab.doc.active = ids.last().copied();
            tab.chosen = ids.to_vec();
            return run(app, ui, C::DuplicateLayer);
        }
        let made = tab.edit("Duplicate Layer", |doc| {
            let order = doc.stacked(ids);
            order
                .iter()
                .filter_map(|&id| doc.duplicate(id))
                .collect::<Vec<_>>()
        });
        tab.doc.active = made.last().copied().or(tab.doc.active);
        tab.chosen = made;
    }
}

fn bin(app: &mut PhotogonApp, ui: &mut Ui) {
    let on = C::DeleteLayer.enabled(app);
    let button = button(ui, on, Icon::Trash, "Delete Layer");
    if button.clicked() {
        let alone = ui.input(|i| i.modifiers.alt);
        app.delete_layers(!alone);
    }
    if let Some(drag) = dropped::<LayerDrag>(ui, &button)
        && let Some(ids) = drag.own(app)
        && let Some(tab) = app.tab_mut()
        && tab.doc.can_do_without(ids)
    {
        tab.edit("Delete Layer", |doc| {
            ids.iter().for_each(|&id| {
                doc.remove(id);
            });
        });
    }
    if let Some(from) = dropped::<MaskDrag>(ui, &button)
        && let Some(tab) = app.tab_mut()
    {
        tab.edit("Delete Layer Mask", |doc| {
            photogon_core::doc::remove_mask(doc, from.0)
        });
    }
    if let Some(drag) = dropped::<FilterDrag>(ui, &button)
        && let Some(tab) = app.tab_mut()
    {
        smart_drag::remove(tab, *drag);
    }
    if let Some(drag) = dropped::<StyleDrag>(ui, &button)
        && let Some(tab) = app.tab_mut()
    {
        tab.edit("Clear Layer Style", |doc| take_style(doc, *drag));
    }
}

/// What was let go over a button this frame, if it is of this kind.
fn dropped<T: std::any::Any + Send + Sync>(
    ui: &Ui,
    button: &Response,
) -> Option<std::sync::Arc<T>> {
    let ctx = ui.ctx();
    DragAndDrop::payload::<T>(ctx)?;
    let at = ctx.input(|i| i.pointer.interact_pos())?;
    if !button.rect.contains(at) || !button.enabled() {
        return None;
    }
    ui.painter()
        .rect_stroke(button.rect, 4.0, (2.0, theme::accent()), StrokeKind::Inside);
    let released = ctx.input(|i| i.pointer.any_released());
    released
        .then(|| DragAndDrop::take_payload::<T>(ctx))
        .flatten()
}
