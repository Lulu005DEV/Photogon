//! Picking up a guide that is already on the picture and moving it.

use egui::{CursorIcon, Response, Ui};
use photogon_core::doc::{Guide, Orientation};

use super::view::View;
use crate::app::PhotogonApp;
use crate::tools::Tool;

/// How close, in screen points, the pointer must be to a guide to pick it up.
const GRAB: f32 = 4.0;

/// A guide on its way: a new one pulled out of a ruler, or one that was
/// already there (`index`).
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    pub orientation: Orientation,
    pub at: f32,
    pub index: Option<usize>,
}

/// The Move tool, or any tool with Ctrl held, picks guides up.
fn may_grab(app: &PhotogonApp, ctrl: bool) -> bool {
    let s = &app.settings.guides;
    s.guides_shown()
        && !s.lock_guides
        && app.transform.is_none()
        && (app.tools.current == Tool::Move || ctrl)
}

fn coordinate(orientation: Orientation, doc: egui::Pos2) -> f32 {
    match orientation {
        Orientation::Vertical => doc.x,
        Orientation::Horizontal => doc.y,
    }
}

fn cursor(orientation: Orientation) -> CursorIcon {
    match orientation {
        Orientation::Vertical => CursorIcon::ResizeHorizontal,
        Orientation::Horizontal => CursorIcon::ResizeVertical,
    }
}

/// Returns whether a guide is being moved, so the tool should leave the
/// pointer alone.
pub fn input(app: &mut PhotogonApp, ui: &Ui, response: &Response, view: View) -> bool {
    let (pressed, down, released, pos, ctrl) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.primary_released(),
            i.pointer.latest_pos(),
            i.modifiers.command,
        )
    });
    let Some(pos) = pos else {
        return false;
    };
    let current = app.current;
    if let Some(drag) = app.workspace.guide_drag.filter(|d| d.index.is_some()) {
        let Some(tab) = app.tabs.get_mut(current) else {
            app.workspace.guide_drag = None;
            return false;
        };
        let index = drag.index.unwrap_or(0);
        let at = coordinate(drag.orientation, view.to_doc(pos)).round();
        ui.ctx().set_cursor_icon(cursor(drag.orientation));
        if let Some(guide) = tab.doc.extras.marks.guides.get_mut(index) {
            guide.at = at;
        }
        app.workspace.guide_drag = Some(Drag { at, ..drag });
        if released || !down {
            app.workspace.guide_drag = None;
            // Dropped back on a ruler (outside the picture area): remove it.
            if !view.area.contains(pos) {
                tab.cancel_gesture();
                tab.edit("Delete Guide", |doc| {
                    if index < doc.extras.marks.guides.len() {
                        doc.extras.marks.guides.remove(index);
                    }
                });
            } else {
                tab.finish_gesture();
            }
        }
        return true;
    }
    if !may_grab(app, ctrl) || !response.hovered() {
        return false;
    }
    let near = {
        let d = view.to_doc(pos);
        let tab = app.tabs.get(current);
        tab.and_then(|t| t.doc.extras.marks.guide_near(d.x, d.y, GRAB / view.scale()))
    };
    let Some(index) = near else {
        return false;
    };
    let Some(tab) = app.tabs.get_mut(current) else {
        return false;
    };
    let guide: Guide = tab.doc.extras.marks.guides[index];
    ui.ctx().set_cursor_icon(cursor(guide.orientation));
    if pressed {
        tab.finish_gesture();
        tab.begin_gesture("Move Guide");
        app.workspace.guide_drag = Some(Drag {
            orientation: guide.orientation,
            at: guide.at,
            index: Some(index),
        });
        return true;
    }
    false
}
