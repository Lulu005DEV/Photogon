//! Two panes in the canvas area, and the notice shown where a picture that
//! lives in its own window would be.

use egui::{Button, Id, Rect, Stroke, StrokeKind, Ui, UiBuilder, ViewportCommand, pos2, vec2};

use super::pane;
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::theme;
use crate::workspace::windows::Other;

const GAP: f32 = 6.0;

/// The areas for the front picture and, when a second pane is open, for the
/// second one.
pub fn areas(app: &PhotogonApp, area: Rect) -> (Rect, Option<Rect>) {
    let Some(split) = app.workspace.windows.split.as_ref() else {
        return (area, None);
    };
    if app.tab().is_none_or(|t| t.detached) {
        return (area, None);
    }
    if split.side_by_side {
        let middle = area.center().x;
        (
            Rect::from_min_max(area.min, pos2(middle - GAP / 2.0, area.bottom())),
            Some(Rect::from_min_max(
                pos2(middle + GAP / 2.0, area.top()),
                area.max,
            )),
        )
    } else {
        let middle = area.center().y;
        (
            Rect::from_min_max(area.min, pos2(area.right(), middle - GAP / 2.0)),
            Some(Rect::from_min_max(
                pos2(area.left(), middle + GAP / 2.0),
                area.max,
            )),
        )
    }
}

/// Outlines the pane you are working in.
pub fn mark_front(ui: &Ui, area: Rect) {
    ui.painter().rect_stroke(
        area,
        0.0,
        Stroke::new(1.5, theme::mark()),
        StrokeKind::Inside,
    );
}

/// Draws the second pane. Clicking it makes it the one you work in.
pub fn show_second(app: &mut PhotogonApp, ui: &mut Ui, rect: Rect) {
    let Some(split) = app.workspace.windows.split.as_mut() else {
        return;
    };
    let id = Id::NULL.with("second-pane");
    let clicked = match split.other {
        Other::Tab(tab_id) => {
            let Some(tab) = app.tabs.iter_mut().find(|t| t.id == tab_id) else {
                return;
            };
            let name = tab.name.clone();
            let shown = (id, name.as_str());
            pane::show(
                ui,
                rect,
                &mut tab.view,
                &tab.cache,
                &tab.doc,
                (&app.checker, &app.settings.view),
                shown,
            )
        }
        Other::Mirror => {
            let Some(tab) = app.tabs.get(app.current) else {
                return;
            };
            let shown = (id, tab.name.as_str());
            pane::show(
                ui,
                rect,
                &mut split.view,
                &split.cache,
                &tab.doc,
                (&app.checker, &app.settings.view),
                shown,
            )
        }
    };
    if !clicked {
        return;
    }
    match split.other {
        Other::Tab(tab_id) => {
            if let Some(index) = app.tabs.iter().position(|t| t.id == tab_id) {
                app.switch_to(index);
            }
        }
        Other::Mirror => {
            if let Some(tab) = app.tabs.get_mut(app.current) {
                std::mem::swap(&mut tab.view, &mut split.view);
            }
        }
    }
}

/// What the main window shows for a picture that is in a window of its own.
pub fn detached_notice(app: &mut PhotogonApp, ui: &mut Ui, area: Rect) {
    let Some(tab) = app.tab() else { return };
    let name = tab.name.clone();
    let ctx = ui.ctx().clone();
    let at = Rect::from_center_size(area.center(), vec2(360.0, 120.0));
    ui.scope_builder(UiBuilder::new().max_rect(at), |ui| {
        ui.vertical_centered(|ui| {
            ui.label(format!("“{name}” is open in its own window."));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Bring Back").clicked() {
                    app.run(&ctx, Command::TabToMain);
                }
                if ui.add(Button::new("Show Window")).clicked() {
                    let id = viewport_of(tab_id_of(app));
                    ctx.send_viewport_cmd_to(id, ViewportCommand::Focus);
                }
            });
        });
    });
}

fn tab_id_of(app: &PhotogonApp) -> u64 {
    app.tab().map_or(0, |t| t.id)
}

/// The id of the operating-system window a tab lives in.
pub fn viewport_of(tab: u64) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("photogon-tab", tab))
}
