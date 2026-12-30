//! The gradient being worked on, drawn over the canvas: its line, its ends
//! and its stops.

use egui::{Color32, Painter, Stroke, StrokeKind, pos2, vec2};

use super::gradient_apply::current;
use crate::app::PhotogonApp;
use crate::canvas::view::View;

pub fn draw(app: &PhotogonApp, painter: &Painter, view: View) {
    let waiting = app.gradient.as_ref().map(|s| s.line);
    let Some(s) = waiting.or_else(|| super::gradient_link::line(app)) else {
        return;
    };
    let screen = |p: (f32, f32)| view.to_screen(pos2(p.0, p.1));
    let (a, b) = (screen(s.a), screen(s.b));
    super::overlay::line(painter, a, b);
    for end in [a, b] {
        painter.circle_filled(end, 5.0, Color32::WHITE);
        painter.circle_stroke(end, 5.0, Stroke::new(1.5, crate::theme::mark()));
    }
    for (i, stop) in current(app).ramp.stops.iter().enumerate() {
        let at = screen(s.at(stop.pos));
        let rect = egui::Rect::from_center_size(at, vec2(11.0, 11.0));
        let [r, g, bl, _] = stop.color;
        painter.rect_filled(rect, 2.0, Color32::from_rgb(r, g, bl));
        let chosen = i == app.gradients.selected;
        let (width, edge) = if chosen {
            (2.5, crate::theme::mark())
        } else {
            (1.5, Color32::WHITE)
        };
        painter.rect_stroke(rect, 2.0, Stroke::new(width, edge), StrokeKind::Outside);
        painter.rect_stroke(
            rect,
            2.0,
            Stroke::new(1.0, Color32::BLACK),
            StrokeKind::Inside,
        );
    }
}
