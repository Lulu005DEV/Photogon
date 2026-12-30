//! A colour ramp drawn as a bar, over a chequerboard so transparency shows.

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, Painter, Rect, Response, Sense, Shape, Ui, pos2, vec2};
use photogon_core::fill::ColorRamp;

fn colour(c: [f32; 4]) -> Color32 {
    let b = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(b(c[0]), b(c[1]), b(c[2]), b(c[3]))
}

/// Paints `ramp` left to right across `rect`.
pub fn paint(painter: &Painter, rect: Rect, ramp: &ColorRamp) {
    painter.rect_filled(rect, 0.0, Color32::from_gray(200));
    let cell = (rect.height() / 2.0).max(3.0);
    let (cols, rows) = (
        (rect.width() / cell).ceil() as i32,
        (rect.height() / cell).ceil() as i32,
    );
    for y in 0..rows {
        for x in (y % 2..cols).step_by(2) {
            let min = rect.min + vec2(x as f32, y as f32) * cell;
            let square = Rect::from_min_size(min, vec2(cell, cell)).intersect(rect);
            painter.rect_filled(square, 0.0, Color32::from_gray(150));
        }
    }
    // Noise has finer bands than the space between two stops.
    let steps = if ramp.noise.is_some() { 200 } else { 64 };
    let mut mesh = Mesh::default();
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let (x, c) = (rect.left() + rect.width() * t, colour(ramp.at(t)));
        for y in [rect.top(), rect.bottom()] {
            mesh.vertices.push(Vertex {
                pos: pos2(x, y),
                uv: WHITE_UV,
                color: c,
            });
        }
    }
    for i in 0..steps as u32 {
        let k = i * 2;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    painter.add(Shape::mesh(mesh));
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, Color32::from_black_alpha(160)),
        egui::StrokeKind::Inside,
    );
}

/// A small clickable picture of a ramp.
pub fn swatch(ui: &mut Ui, ramp: &ColorRamp, size: egui::Vec2) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    paint(ui.painter(), rect, ramp);
    response
}
