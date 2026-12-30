//! Drawing the canvas and its tiles when the view is turned: images become
//! quads rather than rectangles.

use egui::epaint::{Mesh, Vertex};
use egui::{Color32, Painter, Pos2, Shape, Stroke, TextureId};

/// An image drawn on four corners, clockwise from the top left, with the
/// matching texture coordinates.
pub fn textured(painter: &Painter, id: TextureId, corners: [Pos2; 4], uv: [Pos2; 4]) {
    let mut mesh = Mesh::with_texture(id);
    for (pos, uv) in corners.into_iter().zip(uv) {
        mesh.vertices.push(Vertex {
            pos,
            uv,
            color: Color32::WHITE,
        });
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    painter.add(Shape::mesh(mesh));
}

pub fn border(painter: &Painter, corners: [Pos2; 4], stroke: Stroke) {
    let mut closed = corners.to_vec();
    closed.push(corners[0]);
    painter.add(Shape::line(closed, stroke));
}

/// Whether a quad can show inside the clip area at all.
pub fn visible(painter: &Painter, corners: &[Pos2; 4]) -> bool {
    let bounds = egui::Rect::from_points(corners);
    bounds.intersects(painter.clip_rect())
}
