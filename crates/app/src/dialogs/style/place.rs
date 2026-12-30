//! Where the style window opens.

use egui::Context;

use crate::app::PhotogonApp;

/// The window's size, about.
const SIZE: egui::Vec2 = egui::vec2(760.0, 600.0);

/// Where the window opens: on the side of the layer that has more room, so
/// that what is being styled stays in sight.
pub fn beside_layer(app: &PhotogonApp, ctx: &Context) -> egui::Pos2 {
    let screen = ctx.content_rect();
    let layer = app.tab().and_then(|t| {
        let r = t
            .doc
            .content_bounds(t.doc.active?)
            .intersect(t.doc.canvas());
        let a = t.view.to_screen(egui::pos2(r.x as f32, r.y as f32));
        let b = t
            .view
            .to_screen(egui::pos2(r.right() as f32, r.bottom() as f32));
        (!r.is_empty()).then(|| egui::Rect::from_two_pos(a, b))
    });
    let (left, right) = (60.0, screen.right() - SIZE.x - 20.0);
    let x = match layer {
        Some(l) if l.left() - screen.left() < screen.right() - l.right() => {
            (l.right() + 20.0).clamp(left, right.max(left))
        }
        Some(l) => (l.left() - SIZE.x - 20.0).clamp(left, right.max(left)),
        None => left,
    };
    egui::pos2(x, 80.0)
}
