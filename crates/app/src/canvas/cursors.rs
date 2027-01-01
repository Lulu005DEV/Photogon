//! A cursor for each tool, drawn over the canvas. egui can only show the
//! system's cursors, which have nothing for a 300-pixel brush.

use egui::{Color32, CursorIcon, Painter, Pos2, Rect, Shape, Stroke, Ui, vec2};

use photogon_core::paint::{BrushSettings, TipKind};

use super::view::View;
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};
use crate::settings::view::PaintCursor;
use crate::theme;
use crate::tools::shape_handles::Grip;
use crate::tools::{self, Tool};

/// Brushes smaller than this on screen still get a ring this big.
const LEAST_RADIUS: f32 = 2.5;

/// Black under white, so the cursor shows on light and dark pictures.
pub(super) fn outlined(painter: &Painter, f: impl Fn(&Painter, Stroke)) {
    f(painter, Stroke::new(2.5, Color32::from_black_alpha(190)));
    f(painter, Stroke::new(1.0, Color32::WHITE));
}

/// The outline of the tip. A flattened round one is an ellipse; a picture tip
/// shows the circle it lies in.
fn ring(painter: &Painter, at: Pos2, radius: f32, b: &BrushSettings) {
    let flat = if b.tip == TipKind::Round {
        b.roundness
    } else {
        1.0
    };
    let (sin, cos) = b.angle.to_radians().sin_cos();
    let outline = |radius: f32| -> Vec<Pos2> {
        (0..64)
            .map(|i| {
                let (v, u) = (i as f32 / 64.0 * std::f32::consts::TAU).sin_cos();
                let (u, v) = (u * radius, v * radius * flat);
                at + vec2(u * cos - v * sin, u * sin + v * cos)
            })
            .collect()
    };
    outlined(painter, |p, s| {
        p.add(Shape::closed_line(outline(radius), s));
    });
    // A softer brush also shows where its full strength ends.
    if b.tip == TipKind::Round && b.hardness < 0.95 && radius > 8.0 {
        let inner = outline(radius * b.hardness.max(0.05));
        let faint = Stroke::new(1.0, Color32::from_white_alpha(120));
        painter.add(Shape::closed_line(inner, faint));
    }
}

fn crosshair(painter: &Painter, at: Pos2, arm: f32) {
    outlined(painter, |p, s| {
        p.line_segment([at - vec2(arm, 0.0), at - vec2(2.0, 0.0)], s);
        p.line_segment([at + vec2(2.0, 0.0), at + vec2(arm, 0.0)], s);
        p.line_segment([at - vec2(0.0, arm), at - vec2(0.0, 2.0)], s);
        p.line_segment([at + vec2(0.0, 2.0), at + vec2(0.0, arm)], s);
    });
}

/// The outline of the Block eraser.
fn square(painter: &Painter, at: Pos2, half: f32) {
    let rect = Rect::from_center_size(at, vec2(half, half) * 2.0);
    outlined(painter, |p, s| {
        p.rect_stroke(rect, 0.0, s, egui::StrokeKind::Middle);
    });
}

/// A small picture beside the pointer: the tool's own icon, and what else
/// there is to say after it.
fn chip(painter: &Painter, at: Pos2, place: usize, icon: Icon) {
    let right = 10.0 + 22.0 * place as f32;
    let rect = Rect::from_min_size(at + vec2(right, 10.0), vec2(20.0, 20.0));
    painter.rect_filled(rect, 4.0, Color32::from_black_alpha(190));
    painter.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, theme::border()),
        egui::StrokeKind::Inside,
    );
    icons::paint(painter, rect.shrink(3.0), icon, Color32::WHITE);
}

/// What a drag from here would move: nothing with this tool, the layer, or
/// the selected pixels, which are cut out of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carries {
    Nothing,
    Layer,
    Pixels,
}

/// What the Move tool, or Ctrl with another tool, would carry off.
pub fn carries(app: &PhotogonApp, ctrl: bool, at: Pos2) -> Carries {
    let tool = app.tools.current;
    let moves = tool == Tool::Move || app.tools.temp_move || ctrl && tools::lends_move(tool);
    if !moves {
        return Carries::Nothing;
    }
    let inside = app.tab().is_some_and(|t| {
        let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
        t.doc.selection.as_ref().is_some_and(|s| s.get(x, y) >= 128)
    });
    if inside {
        Carries::Pixels
    } else {
        Carries::Layer
    }
}

/// A wavy line below the pointer: a click starts text along the path.
fn wave(painter: &Painter, at: Pos2) {
    let point = |i: u8| {
        let x = f32::from(i) - 9.0;
        at + vec2(x, 12.0 - 2.5 * (x * 0.7).sin())
    };
    let line: Vec<Pos2> = (0..=18).map(point).collect();
    painter.line(
        line.clone(),
        Stroke::new(3.0, Color32::from_black_alpha(160)),
    );
    painter.line(line, Stroke::new(1.0, Color32::WHITE));
}

/// The system's arrow for a handle of a shape.
fn handle_cursor(grip: Grip) -> CursorIcon {
    match grip {
        Grip::Size(0, _) => CursorIcon::ResizeVertical,
        Grip::Size(_, 0) => CursorIcon::ResizeHorizontal,
        Grip::Size(x, y) if x == y => CursorIcon::ResizeNwSe,
        Grip::Size(..) => CursorIcon::ResizeNeSw,
        Grip::End(_) => CursorIcon::Crosshair,
        Grip::Radius(_) => CursorIcon::PointingHand,
        Grip::Turn => CursorIcon::Alias,
    }
}

/// Hides the system cursor and draws this tool's, if the pointer is over the
/// picture and the tool has one of its own.
pub fn draw(app: &PhotogonApp, ui: &Ui, painter: &Painter, view: View, hovered: bool) {
    let tool = app.tools.current;
    if crate::transforming::cursor::draw(app, ui, painter, view, hovered) {
        return;
    }
    if !hovered || app.transform.is_some() {
        return;
    }
    if matches!(
        tool,
        Tool::Text | Tool::TypeMask | Tool::VerticalText | Tool::VerticalTypeMask
    ) {
        ui.ctx().set_cursor_icon(CursorIcon::Text);
        if let Some(at) = ui.input(|i| i.pointer.hover_pos())
            && crate::tools::over_path(app)
        {
            wave(painter, at);
        }
        return;
    }
    if !app.settings.tool_cursors || tool.moves_view() || app.workspace.guide_drag.is_some() {
        return;
    }
    let Some(at) = ui.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    ui.ctx().set_cursor_icon(CursorIcon::None);
    let ctrl = ui.input(|i| i.modifiers.command);
    let carried = carries(app, ctrl, view.to_doc(at));
    if carried != Carries::Nothing {
        crosshair(painter, at, 9.0);
        chip(painter, at, 0, Icon::Move);
        if carried == Carries::Pixels {
            chip(painter, at, 1, Icon::Scissors);
        }
        return;
    }
    if let Some(grip) = tools::shape_handles::hovered(app, view) {
        ui.ctx().set_cursor_icon(handle_cursor(grip));
        return;
    }
    if matches!(tool, Tool::Frame | Tool::Artboard) && !app.tools.pressed {
        let to = view.to_doc(at);
        let icon = if tool == Tool::Frame {
            tools::frame_hits::cursor(app, view, to)
        } else {
            tools::board_parts::cursor(app, view, to)
        };
        if icon != CursorIcon::Crosshair {
            ui.ctx().set_cursor_icon(icon);
            return;
        }
    }
    let icon = match tool {
        Tool::Pen => tools::pen_draw::icon(app, view),
        _ => tool.icon(),
    };
    let prefs = &app.settings.view;
    // Caps Lock gives the other one.
    let caps = app.tools.caps;
    let painting = match prefs.paint_cursor {
        PaintCursor::Precise if caps => PaintCursor::BrushTip,
        _ if caps => PaintCursor::Precise,
        chosen => chosen,
    };
    match (app.tools.brush_at(view.scale()), painting) {
        (Some(b), PaintCursor::BrushTip) => {
            let radius = (b.size * view.scale() / 2.0).max(LEAST_RADIUS);
            if b.tip == TipKind::Square {
                square(painter, at, radius);
            } else {
                ring(painter, at, radius, &b);
            }
            if prefs.crosshair_in_tip {
                outlined(painter, |p, s| {
                    p.circle_filled(at, 0.5, s.color);
                });
            }
        }
        (brush, painting) => {
            crosshair(painter, at, 9.0);
            let bare = if brush.is_some() {
                painting == PaintCursor::Precise
            } else {
                prefs.precise_cursor != caps
            };
            if !bare {
                chip(painter, at, 0, icon);
            }
        }
    }
}
