//! Finding the frame under the pointer.

use egui::{Pos2, Rect, pos2, vec2};
use photogon_core::{Document, IRect, LayerId};

use super::Tool;
use super::box_drag::hold_at;
use crate::app::PhotogonApp;
use crate::canvas::view::View;

/// How near the border counts as on it, in points.
pub(super) const NEAR: f32 = 6.0;

pub fn as_rect(r: IRect) -> Rect {
    Rect::from_min_size(pos2(r.x as f32, r.y as f32), vec2(r.w as f32, r.h as f32))
}

/// A frame at the point, topmost first, and whether its border is there.
pub(super) fn frame_at(doc: &Document, at: Pos2, near: f32) -> Option<(LayerId, bool)> {
    let above = super::moving::layers_at(doc, at);
    for row in doc.all_rows() {
        let layer = doc.layer(row.id)?;
        if !doc.is_shown(row.id) {
            continue;
        }
        if layer.frame().is_some() {
            let r = as_rect(layer.own_box());
            let border = r.expand(near).contains(at) && !r.shrink(near).contains(at);
            if border || r.contains(at) && (above.contains(&row.id) || doc.is_empty_frame(row.id)) {
                return Some((row.id, border));
            }
        } else if above.contains(&row.id) {
            return None;
        }
    }
    None
}

/// The frame at a point, for what is dropped there.
pub fn under(doc: &Document, at: Pos2) -> Option<LayerId> {
    frame_at(doc, at, 0.0).map(|f| f.0)
}

/// Whether the frame of the active layer can be resized by its handles now.
pub fn has_handles(app: &PhotogonApp) -> bool {
    app.tools.current == Tool::Frame && app.transform.is_none() && app.preview.is_none()
}

/// The pointer over a frame: what a press would take hold of.
pub fn cursor(app: &PhotogonApp, view: View, at: Pos2) -> egui::CursorIcon {
    use egui::CursorIcon as I;
    let Some(tab) = app.tab() else {
        return I::Crosshair;
    };
    let near = NEAR / view.scale();
    let active = tab.doc.active_layer().filter(|l| l.frame().is_some());
    let r = active.map(|l| as_rect(l.own_box()));
    if let Some(hold) = r.and_then(|r| hold_at(r, at, 9.0 / view.scale())) {
        return hold.cursor();
    }
    match frame_at(&tab.doc, at, near) {
        Some(_) => I::Move,
        None => I::Crosshair,
    }
}
