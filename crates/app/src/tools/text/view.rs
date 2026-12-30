//! The caret, the selection and the paragraph box, drawn over the canvas.

use egui::{Color32, Painter, Rect, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use kurbo::Point;
use photogon_core::text::Along;

use super::{editing, frame, hit::to_canvas};
use crate::canvas::view::View;
use crate::theme;
use crate::tools::overlay;

pub fn draw(app: &crate::app::PhotogonApp, ui: &Ui, painter: &Painter, view: View) {
    let (Some(session), Some((_, layer, spec))) = (app.tools.text.as_ref(), editing(app)) else {
        return;
    };
    let Some(layout) = session.layout() else {
        return;
    };
    let map = to_canvas(layer, spec);
    let along = Along::of(spec, layout);
    let screen = |x: f32, y: f32| {
        let p = Point::new(f64::from(x), f64::from(y));
        let p = map * along.as_ref().map_or(p, |a| a.at(x, y));
        view.to_screen(pos2(p.x as f32, p.y as f32))
    };
    // Along a line is x for horizontal text and y for vertical text.
    let at = |along: f32, across: f32| {
        if layout.vertical {
            screen(across, along)
        } else {
            screen(along, across)
        }
    };
    let area = layout.frame(spec);
    // The text being edited is underlined, as in Photoshop.
    for line in layout.lines.iter().filter(|l| !l.hidden && l.x1 > l.x0) {
        // A bent line is followed letter by letter.
        let ends = [line.x0, line.x1];
        let steps = if along.is_some() {
            &line.carets[..]
        } else {
            &ends[..]
        };
        let points = steps.iter().map(|&x| at(x, line.baseline)).collect();
        let stroke = Stroke::new(1.0, theme::mark());
        painter.line(points, stroke);
    }
    if spec.box_width.is_some() {
        let corners = [
            (area.x0, area.y0),
            (area.x1, area.y0),
            (area.x1, area.y1),
            (area.x0, area.y1),
        ];
        let mut points: Vec<_> = corners.iter().map(|&(x, y)| screen(x, y)).collect();
        points.push(points[0]);
        painter.extend(Shape::dashed_line(
            &points,
            Stroke::new(1.0, theme::mark()),
            4.0,
            3.0,
        ));
        handles(app, ui, painter, view, layout.overflows());
    }
    let selected = session.selection();
    for line in &layout.lines {
        let (a, b) = (
            selected.start.max(line.chars.start),
            selected.end.min(line.chars.end),
        );
        if a >= b || line.hidden {
            continue;
        }
        let carets = &line.carets[a - line.chars.start..=b - line.chars.start];
        let ends = [carets[0], carets[carets.len() - 1]];
        let steps = if along.is_some() { carets } else { &ends[..] };
        for pair in steps.windows(2) {
            let quad = vec![
                at(pair[0], line.top),
                at(pair[1], line.top),
                at(pair[1], line.bottom),
                at(pair[0], line.bottom),
            ];
            painter.add(Shape::convex_polygon(
                quad,
                theme::mark().gamma_multiply(0.4),
                Stroke::NONE,
            ));
        }
    }
    let blink = ((ui.input(|i| i.time) * 2.0) as u64).is_multiple_of(2);
    if let (true, Some((k, along))) = (
        blink && !session.has_selection(),
        layout.caret(session.caret),
    ) && !layout.lines[k].hidden
    {
        let line = &layout.lines[k];
        overlay::line(painter, at(along, line.top), at(along, line.bottom));
    }
}

/// The handles of a paragraph box, the mark for text that does not fit, and
/// the pointer over them.
fn handles(app: &crate::app::PhotogonApp, ui: &Ui, painter: &Painter, view: View, more: bool) {
    let Some(grips) = frame::grips(app) else {
        return;
    };
    for &(grip, at) in &grips {
        let at = view.to_screen(at);
        overlay::handle(painter, at);
        if more && grip == (1, 1) {
            let r = Rect::from_center_size(at, vec2(11.0, 11.0));
            painter.rect_filled(r, 1.0, Color32::WHITE);
            painter.rect_stroke(r, 1.0, Stroke::new(1.0, theme::mark()), StrokeKind::Inside);
            let ink = Stroke::new(1.5, Color32::BLACK);
            painter.line_segment([at - vec2(3.5, 0.0), at + vec2(3.5, 0.0)], ink);
            painter.line_segment([at - vec2(0.0, 3.5), at + vec2(0.0, 3.5)], ink);
        }
    }
    let over = app
        .tools
        .hover
        .and_then(|(x, y)| frame::cursor(app, pos2(x, y)));
    if let Some(icon) = over {
        ui.ctx().set_cursor_icon(icon);
    }
}
