//! Perspective Warp in the options bar and over the picture.

use super::planes::{Spot, pos};
use super::view::{faint, outline};
use super::{Session, refresh};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::icons;
use crate::theme;
use crate::tools::overlay::handle;
use egui::{Button, Painter, Ui};

pub(super) fn bar(app: &mut PhotogonApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let Some(s) = &mut app.transform else {
        return;
    };
    let mut changed = false;
    let laying = s.laying_out;
    if ui
        .selectable_label(laying, "Layout")
        .on_hover_text("Mark the planes: drag to draw one, drag corners together to join two (L)")
        .clicked()
        && !laying
    {
        s.mark_plane_again();
        changed = true;
    }
    if ui
        .selectable_label(!laying, "Warp")
        .on_hover_text("Move the corners. Shift-click a side to make it straight (W)")
        .clicked()
        && laying
    {
        s.finish_layout();
        changed = true;
    }
    ui.separator();
    if laying {
        let can = s.plane.is_some() && s.facets.faces.len() > 1;
        let remove = ui.add_enabled(can, Button::new("Remove Plane"));
        if remove.on_hover_text("Delete").clicked() {
            s.remove_plane();
        }
    } else {
        for (picture, tip, upright, level) in [
            (
                icons::SPLIT_DOWN,
                "Straighten nearly upright sides",
                true,
                false,
            ),
            (icons::SPLIT_ACROSS, "Level nearly level sides", false, true),
            (
                icons::SPLIT_CROSS,
                "Straighten upright and level sides",
                true,
                true,
            ),
        ] {
            if icons::prim_button(ui, picture, tip, false, 24.0).clicked() {
                s.straighten(upright, level);
                changed = true;
            }
        }
        if ui.button("Remove Warp").clicked() {
            s.facets.to.clone_from(&s.facets.from);
            s.touched = false;
            changed = true;
        }
    }
    if changed {
        refresh(app, &ctx);
    }
}

pub(super) fn draw(s: &Session, painter: &Painter, view: View) {
    let screen = |p: &Spot| view.to_screen(pos(*p));
    let faces = 0..s.facets.faces.len();
    if s.laying_out {
        for f in faces {
            let q = s.facets.marked(f);
            let at = q.map(|p| screen(&p));
            // Thirds show how the plane lies.
            for t in [1.0 / 3.0, 2.0 / 3.0] {
                faint(painter, at[0].lerp(at[1], t), at[3].lerp(at[2], t));
                faint(painter, at[0].lerp(at[3], t), at[1].lerp(at[2], t));
            }
            outline(painter, at);
            if s.plane == Some(f) {
                let line = egui::Stroke::new(1.5, theme::accent());
                painter.add(egui::Shape::closed_line(at.to_vec(), line));
            }
        }
        s.facets
            .from
            .iter()
            .for_each(|p| handle(painter, screen(p)));
        return;
    }
    for f in faces {
        outline(painter, s.facets.moved(f).map(|p| screen(&p)));
    }
    s.facets.to.iter().for_each(|p| handle(painter, screen(p)));
}
