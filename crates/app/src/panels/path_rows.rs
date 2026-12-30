//! A row of the Paths panel: a small picture of the path and its name.

use egui::{Color32, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use kurbo::PathEl;
use photogon_core::doc::PenPath;
use photogon_core::vector::bez_of;

use crate::theme;

pub(super) const ROW: f32 = 38.0;

/// The path drawn on a small white page of the canvas's proportions.
pub(super) fn thumbnail(ui: &Ui, rect: Rect, path: &PenPath, canvas: (f32, f32)) {
    let scale = (rect.width() / canvas.0).min(rect.height() / canvas.1);
    let page = Rect::from_center_size(rect.center(), vec2(canvas.0, canvas.1) * scale);
    let painter = ui.painter().with_clip_rect(page);
    painter.rect_filled(page, 0.0, Color32::from_gray(190));
    let at = |p: kurbo::Point| page.min + vec2(p.x as f32, p.y as f32) * scale;
    let mut run = Vec::new();
    let flush = |run: &mut Vec<egui::Pos2>, closed: bool| {
        if run.len() > 1 {
            let line = Stroke::new(1.0, Color32::BLACK);
            let points = std::mem::take(run);
            if closed {
                painter.add(Shape::convex_polygon(
                    points.clone(),
                    Color32::from_white_alpha(120),
                    Stroke::NONE,
                ));
            }
            painter.add(Shape::line(points, line));
        }
        run.clear();
    };
    let bez = bez_of(&path.commands());
    kurbo::flatten(bez.elements().iter().copied(), 1.0, |el| match el {
        PathEl::MoveTo(p) => {
            flush(&mut run, false);
            run.push(at(p));
        }
        PathEl::LineTo(p) => run.push(at(p)),
        PathEl::ClosePath => {
            run.extend(run.first().copied());
            flush(&mut run, true);
        }
        _ => {}
    });
    flush(&mut run, false);
    let edge = Stroke::new(1.0, theme::border());
    ui.painter()
        .rect_stroke(page, 0.0, edge, StrokeKind::Outside);
}

pub(super) fn row(
    ui: &mut Ui,
    path: &PenPath,
    on: bool,
    soft: bool,
    canvas: (f32, f32),
) -> Response {
    let size = vec2(ui.available_width(), ROW);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let name = &path.name;
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    if on {
        ui.painter().rect_filled(rect, 3.0, theme::accent_deep());
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 3.0, theme::hover());
    }
    let picture = Rect::from_min_size(rect.min + vec2(4.0, 3.0), vec2(44.0, ROW - 6.0));
    thumbnail(ui, picture, path, canvas);
    let left = picture.right() + 8.0;
    let mut job = egui::text::LayoutJob::single_section(
        name.clone(),
        egui::TextFormat {
            font_id: egui::TextStyle::Body.resolve(ui.style()),
            color: theme::text(),
            italics: soft,
            underline: if path.clipping.is_some() {
                Stroke::new(1.0, theme::text())
            } else {
                Stroke::NONE
            },
            ..egui::TextFormat::default()
        },
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.right() - left);
    let text = ui.painter().layout_job(job);
    let at = pos2(left, rect.center().y - text.size().y / 2.0);
    ui.painter().galley(at, text, theme::text());
    if path.clipping.is_some() {
        return response.on_hover_text("The clipping path: layout programs show what lies inside");
    }
    response
}
