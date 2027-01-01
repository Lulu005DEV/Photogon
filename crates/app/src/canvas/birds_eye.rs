//! The bird's-eye view: with H held down, pressing on the picture shows all
//! of it and a frame as big as what the window showed. Letting go looks at
//! where the frame is, at the zoom from before.

use egui::{CursorIcon, Key, Painter, Pos2, Rect, Response, StrokeKind, Ui};

use super::cursors::outlined;
use super::view::View;

/// Returns whether the pointer is used for this. `gliding` is the setting
/// for animated zooms.
pub fn input(
    ui: &Ui,
    response: &Response,
    view: &mut View,
    (width, height): (u32, u32),
    gliding: bool,
) -> bool {
    let (pressed, down, at, now) = ui.input(|i| {
        let pressed = i.key_down(Key::H) && i.pointer.primary_pressed();
        let at = i.pointer.latest_pos();
        (pressed, i.pointer.primary_down(), at, i.time)
    });
    if pressed && response.contains_pointer() && view.birds_eye.is_none() {
        // Ends a zoom that is still on its way.
        view.glide(None, |_| {});
        view.birds_eye = Some(view.zoom);
        view.enlarge = true;
        view.fit(width, height);
    }
    let Some(zoom) = view.birds_eye else {
        return false;
    };
    if down {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        return true;
    }
    let to = at.map_or(view.center, |p| view.to_doc(p));
    let to = to.clamp(Pos2::ZERO, egui::pos2(width as f32, height as f32));
    view.birds_eye = None;
    view.glide(gliding.then_some(now), |v| (v.zoom, v.center) = (zoom, to));
    ui.ctx().request_repaint();
    true
}

/// The frame, round the pointer.
pub fn draw(ui: &Ui, painter: &Painter, view: View) {
    let at = ui.input(|i| i.pointer.latest_pos());
    let (Some(zoom), Some(at)) = (view.birds_eye, at) else {
        return;
    };
    let frame = Rect::from_center_size(at, view.area.size() * (view.zoom / zoom));
    outlined(painter, |p, stroke| {
        p.rect_stroke(frame, 0.0, stroke, StrokeKind::Middle);
    });
}
