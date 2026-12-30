//! The new and current swatches and the two warnings beside them.

use egui::{Color32, Rect, Sense, Shape, Stroke, Ui, WidgetInfo, pos2, vec2};
use photogon_core::Rgba8;
use photogon_core::color_spaces::{is_web_safe, web_safe};

use super::state::Open;
use super::typed;
use crate::panels::color::to_color32;
use crate::theme;

const SWATCH: egui::Vec2 = vec2(74.0, 36.0);

pub fn swatches(ui: &mut Ui, open: &mut Open) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let small = |ui: &mut Ui, text: &str| {
        ui.add_sized([SWATCH.x, 16.0], egui::Label::new(text).selectable(false));
    };
    small(ui, "new");
    let (new, _) = ui.allocate_exact_size(SWATCH, Sense::hover());
    super::swatch::fill(ui.painter(), new, open.shade.color());
    let (old, response) = ui.allocate_exact_size(SWATCH, Sense::click());
    super::swatch::fill(ui.painter(), old, open.old);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, "Current color"));
    if response
        .on_hover_text("Go back to the current color")
        .clicked()
    {
        open.undo();
    }
    small(ui, "current");
}

/// A small warning sign with the color a click changes to under it.
fn warning(ui: &mut Ui, name: &str, tip: &str, to: Rgba8, sign: impl Fn(&Ui, Rect)) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(24.0, 38.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, name));
    let top = Rect::from_min_size(rect.min + vec2(2.0, 0.0), vec2(20.0, 20.0));
    sign(ui, top);
    let chip = Rect::from_min_size(rect.min + vec2(5.0, 22.0), vec2(14.0, 14.0));
    ui.painter().rect_filled(chip, 1.0, to_color32(to));
    let edge = Stroke::new(1.0, theme::text_dim());
    ui.painter()
        .rect_stroke(chip, 1.0, edge, egui::StrokeKind::Outside);
    response.on_hover_text(tip).clicked()
}

pub fn warnings(ui: &mut Ui, open: &mut Open) {
    ui.add_space(16.0);
    let now = open.shade.color();
    let mut to = None;
    if let Some(print) = open
        .print
        .as_ref()
        .filter(|p| !typed::is_inks(now) && !p.can_print(now))
    {
        let near = print.nearest(now);
        let tip = "Warning: out of gamut for printing. Click for the nearest color that prints.";
        if warning(ui, "Out of gamut warning", tip, near, triangle) {
            to = Some(near);
        }
    } else {
        ui.add_space(42.0);
    }
    if !is_web_safe(now) {
        let near = web_safe(now);
        let tip = "Warning: not a web safe color. Click for the nearest web safe color.";
        if warning(ui, "Not web safe warning", tip, near, cube) {
            to = Some(near);
        }
    }
    if let Some(c) = to {
        open.take(c);
    }
}

fn triangle(ui: &Ui, r: Rect) {
    let points = vec![r.center_top(), r.right_bottom(), r.left_bottom()];
    let edge = Stroke::new(1.5, theme::accent());
    ui.painter()
        .add(Shape::convex_polygon(points, Color32::TRANSPARENT, edge));
    let c = r.center();
    let line = [pos2(c.x, r.top() + 7.0), pos2(c.x, r.bottom() - 6.5)];
    ui.painter().line_segment(line, edge);
    ui.painter()
        .circle_filled(pos2(c.x, r.bottom() - 3.5), 1.1, theme::accent());
}

fn cube(ui: &Ui, r: Rect) {
    let edge = Stroke::new(1.3, theme::text());
    let c = r.center();
    let at = |x: f32, y: f32| c + vec2(x, y);
    let rim = [
        at(0.0, -9.0),
        at(8.0, -4.5),
        at(8.0, 4.5),
        at(0.0, 9.0),
        at(-8.0, 4.5),
        at(-8.0, -4.5),
    ];
    ui.painter().add(Shape::closed_line(rim.to_vec(), edge));
    for to in [at(8.0, -4.5), at(-8.0, -4.5), at(0.0, 9.0)] {
        ui.painter().line_segment([c, to], edge);
    }
}
