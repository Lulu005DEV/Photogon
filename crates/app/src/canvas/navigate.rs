//! Zoom and pan from the mouse, wheel and trackpad.

use egui::{CursorIcon, Key, PointerButton, Response, Ui};

use super::view::View;
use crate::settings::view::ViewPrefs;
use crate::tools::Tool;

fn space(ui: &Ui) -> bool {
    crate::widgets::space_is_free(ui.ctx()) && ui.input(|i| i.key_down(Key::Space))
}

/// True while the pointer is being used to pan or zoom rather than to use a
/// tool. `drawing` is a drag that is already under way: Space belongs to it
/// then, to move what is being drawn.
pub fn is_panning(ui: &Ui, tool: Tool, drawing: bool) -> bool {
    tool == Tool::Hand
        || (space(ui) && !drawing)
        || ui.input(|i| i.pointer.button_down(PointerButton::Middle))
}

/// The tool the pointer stands for: Ctrl+Space and Alt+Space are the Zoom
/// tool, in and out.
fn standing_in(ui: &Ui, tool: Tool) -> Tool {
    let (ctrl, alt) = ui.input(|i| (i.modifiers.command, i.modifiers.alt));
    if space(ui) && (ctrl || alt) {
        Tool::Zoom
    } else {
        tool
    }
}

pub fn apply(
    ui: &Ui,
    response: &Response,
    view: &mut View,
    tool: Tool,
    size: (u32, u32),
    (prefs, drawing, outward): (&ViewPrefs, bool, bool),
    free: bool,
) {
    if view.advance(ui.input(|i| i.time)) {
        ui.ctx().request_repaint();
    }
    wheel(ui, response, view, prefs);
    point(ui, response, view, tool, (prefs, drawing, outward));
    if !prefs.overscroll && !free {
        view.keep_in(size);
    }
}

/// The wheel moves the picture up and down, with Ctrl sideways, and with Alt
/// zooms about the pointer. With "Zoom with Scroll Wheel" the plain wheel
/// zooms and Alt moves the picture.
fn wheel(ui: &Ui, response: &Response, view: &mut View, prefs: &ViewPrefs) {
    let Some(pointer) = response.hover_pos() else {
        return;
    };
    let (zoom, scroll, held) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta(), i.modifiers));
    let turned = scroll.x + scroll.y;
    if zoom != 1.0 {
        view.zoom_at(pointer, view.zoom * zoom);
    } else if turned == 0.0 {
        // Nothing to do.
    } else if held.command {
        view.pan(egui::vec2(turned, 0.0));
    } else if held.alt != prefs.wheel_zooms && scroll.y != 0.0 {
        view.zoom_at(pointer, view.zoom * (scroll.y * 0.0025).exp());
    } else {
        view.pan(scroll);
    }
}

fn point(
    ui: &Ui,
    response: &Response,
    view: &mut View,
    tool: Tool,
    (prefs, drawing, outward): (&ViewPrefs, bool, bool),
) {
    let panning = is_panning(ui, tool, drawing);
    let tool = standing_in(ui, tool);
    if panning && tool != Tool::Zoom {
        let middle = response.dragged_by(PointerButton::Middle);
        if middle || response.dragged_by(PointerButton::Primary) {
            view.pan(response.drag_delta());
        }
        if response.hovered() {
            let icon = if response.dragged() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            };
            ui.ctx().set_cursor_icon(icon);
        }
    } else if tool == Tool::RotateView {
        turn(ui, response, view);
    } else if tool == Tool::Zoom && !drawing {
        let out = ui.input(|i| i.modifiers.alt) != outward;
        if response.hovered() {
            ui.ctx().set_cursor_icon(if out {
                CursorIcon::ZoomOut
            } else {
                CursorIcon::ZoomIn
            });
        }
        // Dragging right zooms in, left zooms out, about where the drag began.
        if response.dragged_by(PointerButton::Primary)
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        {
            let step = response.drag_delta().x * 0.01;
            view.zoom_at(origin, view.zoom * step.exp());
        }
        if let Some(pointer) = response.interact_pointer_pos()
            && response.clicked()
        {
            let factor = if out { 0.5 } else { 2.0 };
            let now = prefs.animated_zoom.then(|| ui.input(|i| i.time));
            view.glide(now, |v| v.zoom_at(pointer, v.zoom * factor));
            ui.ctx().request_repaint();
        }
    }
}

/// Dragging turns the canvas about the middle of the area; Shift keeps to
/// steps of 15 degrees.
fn turn(ui: &Ui, response: &Response, view: &mut View) {
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }
    let Some(at) = response.interact_pointer_pos() else {
        return;
    };
    if !response.dragged_by(PointerButton::Primary) {
        return;
    }
    let centre = view.area.center();
    let before = (at - response.drag_delta() - centre).angle();
    let now = (at - centre).angle();
    let mut angle = view.angle + now - before;
    if ui.input(|i| i.modifiers.shift) {
        let step = std::f32::consts::PI / 12.0;
        angle = (angle / step).round() * step;
    }
    view.rotate_to(angle);
}
