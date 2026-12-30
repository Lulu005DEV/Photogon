//! Alt and a drag with the right button change the brush where it is: left
//! and right its size, up a softer edge, down a harder one.

use egui::epaint::{Mesh, Vertex};
use egui::{Color32, Painter, PointerButton, Pos2, Response, Ui, vec2};

use super::Tool;
use crate::app::PhotogonApp;
use crate::canvas::readout;
use crate::canvas::view::View;

/// The pointer travel, in points, that takes hardness from nothing to full.
const TRAVEL: f32 = 200.0;

#[derive(Clone, Copy)]
pub struct Resize {
    /// Where the drag began, on screen; the circle stays there.
    from: Pos2,
    size: f32,
    hardness: f32,
}

/// Follows the gesture. True while it is under way, so that nothing else
/// takes the pointer.
pub fn input(app: &mut PhotogonApp, ui: &Ui, response: &Response, view: View) -> bool {
    let (down, alt, origin, at) = ui.input(|i| {
        let p = &i.pointer;
        (
            p.button_down(PointerButton::Secondary),
            i.modifiers.alt,
            p.press_origin(),
            p.latest_pos(),
        )
    });
    if !down {
        return app.tools.resizing.take().is_some();
    }
    let hardens = app.tools.current != Tool::Pencil;
    let started = app.tools.resizing;
    if !super::brush_picker::offered(app) {
        return false;
    }
    let Some(brush) = app.tools.brush_mut() else {
        return false;
    };
    let start = match started {
        Some(start) => start,
        None => {
            let Some(from) = origin.filter(|_| alt && response.is_pointer_button_down_on()) else {
                return false;
            };
            Resize {
                from,
                size: brush.size,
                hardness: brush.hardness,
            }
        }
    };
    if let Some(at) = at {
        let moved = at - start.from;
        // The edge of the circle keeps up with the pointer.
        let size = start.size + 2.0 * moved.x / view.scale();
        brush.size = size.round().clamp(1.0, 2000.0);
        if hardens {
            brush.hardness = (start.hardness + moved.y / TRAVEL).clamp(0.0, 1.0);
        }
    }
    app.tools.resizing = Some(start);
    true
}

/// A disc that is solid to `hardness` of its radius and clear at the rim.
fn disc(at: Pos2, radius: f32, hardness: f32) -> Mesh {
    const SIDES: u32 = 64;
    let solid = Color32::from_rgba_unmultiplied(235, 60, 50, 150);
    let mut mesh = Mesh::default();
    let mut put = |pos: Pos2, color: Color32| {
        mesh.vertices.push(Vertex {
            pos,
            uv: egui::epaint::WHITE_UV,
            color,
        });
    };
    put(at, solid);
    for i in 0..SIDES {
        let angle = i as f32 / SIDES as f32 * std::f32::consts::TAU;
        let out = vec2(angle.cos(), angle.sin()) * radius;
        put(at + out * hardness.clamp(0.0, 0.98), solid);
        put(at + out, Color32::TRANSPARENT);
    }
    for i in 0..SIDES {
        let (a, b) = (1 + 2 * i, 1 + 2 * ((i + 1) % SIDES));
        mesh.add_triangle(0, a, b);
        mesh.add_triangle(a, a + 1, b);
        mesh.add_triangle(b, a + 1, b + 1);
    }
    mesh
}

/// The live circle and the numbers beside it.
pub fn draw(app: &PhotogonApp, painter: &Painter, view: View) {
    let (Some(resize), Some(brush)) = (app.tools.resizing, app.tools.brush_at(view.scale())) else {
        return;
    };
    let radius = (brush.size * view.scale() / 2.0).max(1.0);
    let hardness = if brush.aliased { 1.0 } else { brush.hardness };
    painter.add(disc(resize.from, radius, hardness));
    painter.circle_stroke(resize.from, radius, (1.0, Color32::WHITE));
    let mut lines = vec![format!("Diameter: {:.0} px", brush.size)];
    if !brush.aliased {
        lines.push(format!("Hardness: {:.0}%", brush.hardness * 100.0));
    }
    let wide = radius.min(painter.clip_rect().width() / 3.0) + 14.0;
    let gap = vec2(wide, 4.0);
    readout::paint(painter, resize.from, gap, app.settings.view.readout, &lines);
}
