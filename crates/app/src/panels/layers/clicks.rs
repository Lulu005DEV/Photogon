//! What clicks and double-clicks on the parts of a row do.

use egui::{Modifiers, Response, Ui};
use photogon_core::doc::{FramePart, Row};
use photogon_core::select::{self, SelectOp};
use photogon_core::{LayerId, LayerKind};

use super::info::Info;
use super::select as picking;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, NewLayer};
use crate::session::Tab;
use crate::workspace::layout::PanelId;

fn op(held: Modifiers) -> SelectOp {
    match (held.shift, held.alt) {
        (true, true) => SelectOp::Intersect,
        (true, _) => SelectOp::Add,
        (_, true) => SelectOp::Subtract,
        _ => SelectOp::Replace,
    }
}

/// Loads a layer's pixels as the selection. Shift adds, Alt subtracts, both
/// together intersect.
pub fn load_selection(tab: &mut Tab, id: LayerId, held: Modifiers) {
    tab.edit("Load Selection", |doc| {
        select::load_layer(doc, id, op(held))
    });
}

/// Picks a layer by clicking its row: plain, with Ctrl or with Shift.
pub(super) fn plain(app: &mut PhotogonApp, ui: &Ui, response: &Response, row: Row, rows: &[Row]) {
    if !response.clicked() {
        return;
    }
    let held = ui.input(|i| i.modifiers);
    if held.alt {
        return;
    }
    if let Some(tab) = app.tabs.get_mut(app.current) {
        picking::click(tab, rows, row.id, held);
    }
}

fn held_keys(ui: &Ui) -> bool {
    ui.input(|i| i.modifiers.any())
}

/// Renames on a double-click on the name; for the Background that is the New
/// Layer dialog, as in Photoshop.
pub(super) fn name(app: &mut PhotogonApp, response: &Response, row: Row, info: &Info) {
    if !response.double_clicked() || response.ctx.input(|i| i.modifiers.any()) {
        return;
    }
    if info.background {
        app.dialog = Some(Dialog::NewLayer(NewLayer::for_background()));
    } else {
        app.layer_panel.renaming = Some((row.id, info.name.clone()));
    }
}

/// A double-click on the empty part of a row, or on a pixel thumbnail.
pub(super) fn blank(app: &mut PhotogonApp, ui: &Ui, response: &Response, row: Row, info: &Info) {
    if response.double_clicked() && !held_keys(ui) {
        open_style(app, row.id, info);
    }
}

fn open_style(app: &mut PhotogonApp, id: LayerId, info: &Info) {
    if info.background {
        app.dialog = Some(Dialog::NewLayer(NewLayer::for_background()));
    } else if info.adjustment {
        app.open_panel(PanelId::Properties);
    } else {
        app.style_layer(id, None);
    }
}

pub(super) fn thumbnail(
    app: &mut PhotogonApp,
    ui: &Ui,
    response: &Response,
    row: Row,
    rows: &[Row],
    info: &Info,
) {
    let held = ui.input(|i| i.modifiers);
    if response.clicked()
        && let Some(tab) = app.tabs.get_mut(app.current)
    {
        if held.command && !info.adjustment {
            load_selection(tab, row.id, held);
        } else {
            picking::click(tab, rows, row.id, held);
            (tab.mask_of, tab.vector_of) = (None, None);
            tab.proof.aids.mask_alone = None;
        }
    }
    if !response.double_clicked() || held.any() {
        return;
    }
    if app.pick_fill_color(ui.ctx(), row.id) {
        return;
    }
    let kind = app
        .tab()
        .and_then(|t| t.doc.layer(row.id))
        .map(|l| &l.props.kind);
    match kind {
        Some(LayerKind::Text(_)) => crate::tools::edit_text_layer(app, row.id),
        Some(LayerKind::Smart(_)) => {
            let ctx = ui.ctx().clone();
            app.edit_contents(&ctx);
        }
        Some(LayerKind::Adjustment(_) | LayerKind::Fill(_)) => {
            app.open_panel(PanelId::Properties);
        }
        _ => open_style(app, row.id, info),
    }
}

/// A click on one of the two pictures of a frame picks that part of it, and
/// both with Shift.
pub(super) fn part(
    app: &mut PhotogonApp,
    ui: &Ui,
    response: &Response,
    id: LayerId,
    of: FramePart,
) {
    let held = ui.input(|i| i.modifiers);
    if response.clicked()
        && !held.command
        && !held.alt
        && let Some(tab) = app.tab_mut()
    {
        tab.doc.active = Some(id);
        tab.chosen = vec![id];
        tab.pick_part(id, if held.shift { FramePart::Both } else { of });
    }
}

/// Clicks on a mask thumbnail. Plain makes it the target; Shift switches it
/// off and on; Alt shows it alone, with Shift as a red overlay; Ctrl loads it.
pub(super) fn mask(app: &mut PhotogonApp, ui: &Ui, response: &Response, row: Row) {
    let held = ui.input(|i| i.modifiers);
    if response.double_clicked() && !held.any() {
        app.open_panel(PanelId::Properties);
    }
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    if !response.clicked() {
        return;
    }
    let id = row.id;
    if held.command {
        tab.edit("Load Selection", |doc| select::load_mask(doc, id, op(held)));
        return;
    }
    if held.shift && !held.alt {
        tab.edit("Toggle Mask", |doc| {
            if let Some(l) = doc.layer_mut(id) {
                l.props.mask_disabled = !l.props.mask_disabled;
            }
        });
        return;
    }
    tab.doc.active = Some(id);
    tab.chosen = vec![id];
    tab.paint_mask(id);
    if held.alt {
        let aids = &mut tab.proof.aids;
        let view = if held.shift {
            &mut aids.mask_overlay
        } else {
            &mut aids.mask_alone
        };
        *view = if *view == Some(id) { None } else { Some(id) };
    }
}

pub(super) fn vector(app: &mut PhotogonApp, ui: &Ui, response: &Response, row: Row) {
    let held = ui.input(|i| i.modifiers);
    if response.double_clicked() && !held.any() {
        app.open_panel(PanelId::Properties);
    }
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    if !response.clicked() {
        return;
    }
    let id = row.id;
    if held.command {
        tab.edit("Load Selection", |doc| {
            select::load_vector_mask(doc, id, op(held))
        });
    } else if held.shift {
        tab.edit("Toggle Vector Mask", |doc| {
            if let Some(v) = doc.layer_mut(id).and_then(|l| l.props.vector_mask.as_mut()) {
                v.disabled = !v.disabled;
            }
        });
    } else {
        // A second click lets the path go again.
        let on = tab.vector_target() != Some(id);
        tab.doc.active = Some(id);
        tab.chosen = vec![id];
        tab.mask_of = None;
        tab.vector_of = on.then_some(id);
    }
}

/// The right-click menu, on any part of the row. Right-clicking outside the
/// selection selects that layer first.
pub(super) fn context_menu(
    app: &mut PhotogonApp,
    response: &Response,
    row: Row,
    rows: &[Row],
    picked: &[LayerId],
) {
    if response.secondary_clicked() && !picked.contains(&row.id) {
        picking::click(&mut app.tabs[app.current], rows, row.id, Modifiers::NONE);
    }
    response.context_menu(|ui| crate::menus::layer_context(app, ui));
}
