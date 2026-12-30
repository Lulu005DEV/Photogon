//! The right button on the picture: the brush picker, the layers under the
//! pointer, or a menu.

use egui::{Button, Popup, Response, Ui, pos2};
use photogon_core::{Document, LayerId};

use super::view::View;
use crate::app::PhotogonApp;
use crate::menus::{beside_menu, canvas_menu, gutter, ticked};
use crate::tools::{Tool, brush_picker, moving};

pub fn show(app: &mut PhotogonApp, ui: &Ui, response: &Response, view: View) {
    let held = ui.input(|i| i.modifiers);
    let clicked = response.secondary_clicked();
    let at = response.interact_pointer_pos().filter(|_| clicked);
    if let Some(at) = at {
        // The Move tool asks which layer; Ctrl asks with any other tool.
        let which = app.tools.current == Tool::Move || held.command;
        let p = view.to_doc(at);
        let beside = app
            .tab()
            .is_some_and(|t| !covers(&t.doc, p) && app.transform.is_none());
        app.workspace.beside_picture = beside;
        let layers = which && app.transform.is_none() && !beside;
        app.workspace.layers_at = layers.then_some((p.x, p.y));
    }
    if brush_picker::offered(app) {
        let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(response));
        let which = clicked && (app.workspace.layers_at.is_some() || app.workspace.beside_picture);
        if !which && !open {
            if let Some(at) = at.filter(|_| !held.alt) {
                brush_picker::open(app, ui.ctx(), at);
            }
            return;
        }
    }
    response.context_menu(|ui| {
        if app.transform.is_some() {
            crate::transforming::menu(app, ui);
        } else if app.workspace.beside_picture {
            beside_menu(app, ui);
        } else if let Some(at) = app.workspace.layers_at {
            layers(app, ui, at);
        } else {
            canvas_menu(app, ui);
        }
    });
}

/// Whether a point is on the canvas or on one of its artboards.
fn covers(doc: &Document, p: egui::Pos2) -> bool {
    let on =
        |x: f32, y: f32, w: f32, h: f32| (x..x + w).contains(&p.x) && (y..y + h).contains(&p.y);
    let boards = super::picture::boards(doc);
    if boards.is_empty() {
        return on(0.0, 0.0, doc.width as f32, doc.height as f32);
    }
    boards
        .iter()
        .any(|b| on(b.x as f32, b.y as f32, b.w as f32, b.h as f32))
}

/// The layers with something at `at`, top first. Choosing one picks it.
fn layers(app: &mut PhotogonApp, ui: &mut Ui, at: (f32, f32)) {
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let found = moving::layers_at(&tab.doc, pos2(at.0, at.1));
    if found.is_empty() {
        ui.weak("No layer has anything here.");
        return;
    }
    gutter(ui);
    let mut chosen: Option<LayerId> = None;
    for id in found {
        let Some(name) = tab.doc.layer(id).map(|l| l.props.name.clone()) else {
            continue;
        };
        let on = tab.doc.active == Some(id);
        if ticked(ui, true, on, &name, Button::new(&name)).clicked() {
            chosen = Some(id);
        }
    }
    if let Some(id) = chosen {
        tab.finish_gesture();
        tab.doc.active = Some(id);
        tab.chosen = vec![id];
        tab.mask_of = None;
        ui.close();
    }
}
