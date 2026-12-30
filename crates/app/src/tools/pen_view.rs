//! Drawing the current path, and the options bar of the Pen and path tools.

use egui::{Painter, Pos2, Ui, pos2};
use photogon_core::doc::{Anchor, PenPath, Point};
use photogon_core::vector::pen as ops;

use super::overlay::{handle, line};
use super::path_actions;
use super::shape_bar::{mode, pen_actions};
use super::shape_menus::operations;
use super::shape_options::DrawMode;
use super::{Tool, shape_looks};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::dialogs::{Dialog, PathDialog};
use crate::icons::{self, Icon};
use crate::theme;

fn bezier(a: &Anchor, b: &Anchor, t: f32) -> Point {
    let u = 1.0 - t;
    let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    let points = [a.point, a.after, b.before, b.point];
    [0, 1].map(|k| (0..4).map(|i| weights[i] * points[i][k]).sum())
}

fn curve(painter: &Painter, view: View, a: &Anchor, b: &Anchor) {
    let screen = |p: Point| -> Pos2 { view.to_screen(pos2(p[0], p[1])) };
    let straight = a.after == a.point && b.before == b.point;
    let steps = if straight { 1 } else { 32 };
    let mut from = screen(a.point);
    for i in 1..=steps {
        let to = screen(bezier(a, b, i as f32 / steps as f32));
        line(painter, from, to);
        from = to;
    }
}

/// The line of a path without its points.
pub fn outline(painter: &Painter, view: View, path: &PenPath) {
    for sub in &path.subpaths {
        for pair in sub.anchors.windows(2) {
            curve(painter, view, &pair[0], &pair[1]);
        }
        if sub.closed
            && let (Some(first), Some(last)) = (sub.anchors.first(), sub.anchors.last())
        {
            curve(painter, view, last, first);
        }
    }
}

/// The segment a click would add, from the last point to the pointer.
fn rubber_band(app: &PhotogonApp, painter: &Painter, view: View, path: &PenPath) {
    let pen = &app.tools.pen;
    let wanted = app.tools.options.shape.rubber_band
        && pen.drawing
        && !app.tools.pressed
        && matches!(app.tools.current, Tool::Pen | Tool::CurvaturePen);
    if let (true, Some((x, y)), Some(last)) = (
        wanted,
        app.tools.hover,
        path.subpaths.last().and_then(|s| s.anchors.last()),
    ) {
        curve(painter, view, last, &Anchor::corner([x, y]));
    }
}

pub fn draw(app: &PhotogonApp, painter: &Painter, view: View) {
    let Some(path) = app.tab().and_then(|t| app.tools.pen.current(t)) else {
        return;
    };
    let screen = |p: Point| -> Pos2 { view.to_screen(pos2(p[0], p[1])) };
    outline(painter, view, &path);
    rubber_band(app, painter, view, &path);
    for (s, sub) in path.subpaths.iter().enumerate() {
        for (i, a) in sub.anchors.iter().enumerate() {
            if app.tools.pen.selected == Some((s, i)) || app.tools.pen.pick.has((s, i)) {
                for h in [a.before, a.after] {
                    if h != a.point {
                        line(painter, screen(a.point), screen(h));
                        painter.circle_filled(screen(h), 3.5, theme::mark());
                    }
                }
                painter.circle_filled(screen(a.point), 5.0, theme::mark());
            } else {
                handle(painter, screen(a.point));
            }
        }
    }
    if let Some((a, b)) = app.tools.pen.pick.marquee {
        let area = egui::Rect::from_two_pos(screen([a.x, a.y]), screen([b.x, b.y]));
        painter.rect_stroke(
            area,
            0.0,
            egui::Stroke::new(1.0, theme::mark()),
            egui::StrokeKind::Inside,
        );
    }
}

/// What the buttons in the bar make of the path.
#[derive(Clone, Copy)]
pub enum Action {
    Select,
    Mask,
    Shape,
}

pub fn run(app: &mut PhotogonApp, action: Action, path: PenPath) {
    match action {
        Action::Select => {
            app.dialog = Some(Dialog::Path(PathDialog::Selection {
                path,
                feather: 0.0,
                anti_alias: true,
                op: photogon_core::select::SelectOp::Replace,
            }));
        }
        Action::Mask => path_actions::mask(app, &path),
        Action::Shape => {
            let look = super::pen_start::look(app);
            if let Some(tab) = app.tab_mut() {
                tab.edit("Shape from Path", |doc| {
                    ops::to_shape_layer_as(doc, &path, look).is_some()
                });
            }
        }
    }
}

/// Rubber Band, behind a gear as in Photoshop.
fn more(app: &mut PhotogonApp, ui: &mut Ui) {
    let response = icons::button(ui, Icon::Gear, "More Pen options", false, 26.0);
    egui::Popup::menu(&response).show(|ui| {
        ui.checkbox(&mut app.tools.options.shape.rubber_band, "Rubber Band")
            .on_hover_text("Shows the next piece of the path before you click");
    });
}

pub fn bar(app: &mut PhotogonApp, ui: &mut Ui) {
    let tool = app.tools.current;
    let draws = matches!(tool, Tool::Pen | Tool::FreeformPen | Tool::CurvaturePen);
    let picks = matches!(tool, Tool::PathSelect | Tool::DirectSelect);
    if draws {
        let all = [DrawMode::Shape, DrawMode::Path];
        mode(ui, &mut app.tools.options.shape.pen_mode, &all);
        ui.separator();
    }
    let on_shape = shape_looks::layer_spec(app).is_some();
    let shape = draws && app.tools.options.shape.pen_mode == DrawMode::Shape;
    if shape || picks && on_shape {
        shape_looks::show(app, ui, false);
        ui.separator();
        operations(app, ui, DrawMode::Shape);
    } else {
        pen_actions(app, ui);
    }
    if draws {
        ui.separator();
        more(app, ui);
    }
    if tool == Tool::Pen {
        ui.checkbox(
            &mut app.tools.options.shape.auto_add_delete,
            "Auto Add/Delete",
        )
        .on_hover_text("A click on the path adds a point, a click on a point removes it");
    }
}
