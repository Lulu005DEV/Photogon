//! The handles of the Blur Gallery filters, drawn on the canvas while their
//! dialog is open and dragged with the mouse.

use egui::{Color32, Painter, Response, Shape, Stroke, Ui, pos2};
use photogon_core::IRect;
use photogon_core::filter::fx::{Fx, drag_handle, guides, handles};

use super::view::View;
use crate::app::PhotogonApp;
use crate::dialogs::Dialog;

/// How close the pointer must be to pick up a handle, in screen points.
const GRAB: f32 = 12.0;

fn frame_of(app: &PhotogonApp) -> Option<IRect> {
    let tab = app.tab()?;
    Some(photogon_core::select::bounds(&tab.doc).unwrap_or(tab.doc.canvas()))
}

fn setting_up(app: &PhotogonApp) -> Option<(&Fx, IRect)> {
    let frame = frame_of(app)?;
    match &app.dialog {
        Some(Dialog::Effect(d)) => d.fx().map(|fx| (fx, frame)),
        _ => None,
    }
}

/// Picks up and moves handles. Returns whether the pointer is busy with one,
/// so the current tool should leave it alone.
pub fn input(app: &mut PhotogonApp, ui: &Ui, response: &Response, view: View) -> bool {
    let Some(frame) = frame_of(app) else {
        return false;
    };
    let Some(Dialog::Effect(d)) = &mut app.dialog else {
        return false;
    };
    let Some(fx) = d.fx_mut() else {
        return false;
    };
    let list = handles(fx, frame);
    if list.is_empty() {
        return false;
    }
    let key = response.id.with("blur-handle");
    let (pressed, down, pos) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.interact_pos(),
        )
    });
    let mut held: Option<usize> = ui.data(|m| m.get_temp(key));
    if !down {
        held = None;
    }
    if pressed
        && response.hovered()
        && let Some(p) = pos
    {
        held = list
            .iter()
            .map(|h| (h.id, view.to_screen(pos2(h.at.0, h.at.1)).distance(p)))
            .filter(|(_, d)| *d <= GRAB)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id);
    }
    ui.data_mut(|m| match held {
        Some(id) => {
            m.insert_temp(key, id);
        }
        None => m.remove::<usize>(key),
    });
    let (Some(id), Some(p)) = (held, pos) else {
        return false;
    };
    let to = view.to_doc(p);
    let before = *fx;
    drag_handle(fx, frame, id, (to.x, to.y));
    if *fx != before {
        d.changed();
    }
    true
}

pub fn draw(app: &PhotogonApp, painter: &Painter, view: View) {
    let Some((fx, frame)) = setting_up(app) else {
        return;
    };
    let screen = |p: (f32, f32)| view.to_screen(pos2(p.0, p.1));
    for line in guides(fx, frame) {
        let points: Vec<_> = line.into_iter().map(screen).collect();
        painter.add(Shape::line(
            points.clone(),
            Stroke::new(3.0, Color32::from_black_alpha(140)),
        ));
        painter.add(Shape::line(points, Stroke::new(1.5, Color32::WHITE)));
    }
    for h in handles(fx, frame) {
        let at = screen(h.at);
        painter.circle_filled(at, 6.0, Color32::WHITE);
        painter.circle_stroke(at, 6.0, Stroke::new(1.5, Color32::BLACK));
    }
}
