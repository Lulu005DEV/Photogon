//! What tools draw on top of the canvas.

use egui::{Color32, CursorIcon, Painter, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use photogon_core::paint::BrushSettings;

use super::Tool;
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::theme;

/// A line that stays visible on any background.
pub fn line(painter: &Painter, a: egui::Pos2, b: egui::Pos2) {
    painter.line_segment([a, b], Stroke::new(3.0, Color32::from_black_alpha(150)));
    painter.line_segment([a, b], Stroke::new(1.0, Color32::WHITE));
}

pub fn handle(painter: &Painter, at: egui::Pos2) {
    let r = Rect::from_center_size(at, vec2(8.0, 8.0));
    painter.rect_filled(r, 1.0, Color32::WHITE);
    // Dark enough for a white picture, too.
    let edge = Stroke::new(1.5, theme::accent_strong());
    painter.rect_stroke(r, 1.0, edge, StrokeKind::Inside);
}

/// A brush of this diameter, for drawing the cursor.
fn sized(size: f32) -> BrushSettings {
    BrushSettings {
        size,
        ..BrushSettings::default()
    }
}

pub fn draw(app: &PhotogonApp, ui: &Ui, painter: &Painter, view: View, hovered: bool) {
    let hover = app.tools.hover.map(|(x, y)| view.to_screen(pos2(x, y)));
    let brush = match app.tools.current {
        // Brushes have a cursor of their own unless that is switched off.
        _ if app.tools.brush_at(1.0).is_some() => app
            .tools
            .brush_at(view.scale())
            .filter(|_| !app.settings.tool_cursors),
        Tool::QuickSelect | Tool::SelectionBrush => Some(sized(app.tools.options.pick.quick_size)),
        Tool::AdjustBrush => Some(sized(app.tools.options.pick.adjust_size)),
        _ => None,
    };
    // While a transform waits to be applied the brush is locked, so no ring.
    let brush = brush.filter(|_| app.transform.is_none());
    if let (Some(brush), Some(at)) = (brush, hover.filter(|_| hovered)) {
        let radius = (brush.radius() * view.scale()).max(2.0);
        painter.circle_stroke(at, radius, Stroke::new(1.0, Color32::from_black_alpha(180)));
        painter.circle_stroke(at, radius + 1.0, Stroke::new(1.0, Color32::WHITE));
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }
    super::following::show(app, painter, view);
    super::sample_ring::draw(app, painter, view);
    super::brush_drag::draw(app, painter, view);
    super::gradient_view::draw(app, painter, view);
    super::guides::draw(app, painter, view);
    selection_shape(app, painter, view);
    super::source_view::draw(app, ui, painter, view, hovered);
    super::carry::preview(app, painter, view);
    let extras = &app.settings.guides;
    if extras.shows(|s| s.slices) || matches!(app.tools.current, Tool::Slice | Tool::SliceSelect) {
        super::slicing_view::draw(app, painter, view);
    }
    super::box_view::artboards(app, painter, view);
    super::box_view::frames(app, painter, view);
    super::marks_view::draw(app, painter, view);
    super::shape_handles::draw(app, painter, view);
    let on_vector = app.tab().is_some_and(|t| t.vector_target().is_some());
    if extras.shows(|s| s.target_path) {
        if super::pen::uses_paths(app.tools.current) || on_vector {
            super::pen_view::draw(app, painter, view);
        } else if let Some(path) = app.tab().and_then(|t| app.tools.pen.shown(t)) {
            super::pen_view::outline(painter, view, &path);
        }
    }
    super::text_line::draw(app, painter, view);
    super::text::draw(app, ui, painter, view);
    if let Some(c) = &app.tools.corners {
        super::perspective::draw(painter, view, c);
    }
    if let Some(c) = app.tools.crop {
        let tools = &app.tools;
        super::crop_view::draw(painter, view, &c, &tools.options.crop, tools.pressed);
    }
}

/// The marquee or lasso path while it is being drawn.
fn selection_shape(app: &PhotogonApp, painter: &Painter, view: View) {
    let screen = |x: f32, y: f32| view.to_screen(pos2(x, y));
    if let Some(drag) = app.tools.select.as_ref().filter(|d| !d.rect.is_empty()) {
        let r = drag.rect;
        let area = Rect::from_min_max(
            screen(r.x as f32, r.y as f32),
            screen(r.right() as f32, r.bottom() as f32),
        );
        if app.tools.current == Tool::EllipseSelect {
            let (c, half) = (area.center(), area.size() / 2.0);
            let point = |i: u16| {
                let a = f32::from(i) / 72.0 * std::f32::consts::TAU;
                c + vec2(half.x * a.cos(), half.y * a.sin())
            };
            for i in 0..72 {
                line(painter, point(i), point(i + 1));
            }
        } else {
            let corners = [area.left_top(), area.right_top(), area.right_bottom()];
            for pair in corners.windows(2) {
                line(painter, pair[0], pair[1]);
            }
            line(painter, area.right_bottom(), area.left_bottom());
            line(painter, area.left_bottom(), area.left_top());
        }
    }
    let mut points: Vec<_> = app.tools.points.iter().map(|p| screen(p.0, p.1)).collect();
    // The polygonal lasso shows a rubber band to the pointer.
    if app.tools.current == Tool::PolyLasso
        && !points.is_empty()
        && let Some((x, y)) = app.tools.hover
    {
        points.push(screen(x, y));
    }
    for pair in points.windows(2) {
        line(painter, pair[0], pair[1]);
    }
}
