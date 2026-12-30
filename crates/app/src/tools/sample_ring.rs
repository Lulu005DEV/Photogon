//! The sampling ring: while the Eyedropper is down, a ring round the pointer
//! shows the new color in its upper half and the old one in its lower half.

use egui::{Color32, Painter, Pos2, Shape, Stroke, pos2, vec2};

use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::panels::color::to_color32;

/// Half a ring as a thick line, from angle `from` for half a turn.
fn half(painter: &Painter, at: Pos2, radius: f32, wide: f32, from: f32, color: Color32) {
    let points = (0..=32)
        .map(|i| {
            let a = from + i as f32 / 32.0 * std::f32::consts::PI;
            at + vec2(a.cos(), a.sin()) * radius
        })
        .collect();
    painter.add(Shape::line(points, Stroke::new(wide, color)));
}

pub fn draw(app: &PhotogonApp, painter: &Painter, view: View) {
    let (Some(old), Some((x, y))) = (app.tools.sampled_from, app.tools.hover) else {
        return;
    };
    if !app.tools.options.sample_ring {
        return;
    }
    let at = view.to_screen(pos2(x, y));
    // A grey ring outside, so the colors are seen against something neutral.
    painter.circle_stroke(at, 46.0, Stroke::new(12.0, Color32::from_gray(128)));
    let pi = std::f32::consts::PI;
    half(painter, at, 34.0, 13.0, pi, to_color32(app.foreground));
    half(painter, at, 34.0, 13.0, 0.0, to_color32(old));
    for r in [27.5, 40.5, 52.0] {
        painter.circle_stroke(at, r, Stroke::new(1.0, Color32::from_black_alpha(160)));
    }
}
