//! A small ring that turns while something is being worked out.

use egui::epaint::PathShape;
use egui::{Rect, Response, Sense, Stroke, Ui, Vec2, pos2};

/// Turns a second, in steps. Drawing the window as often as the screen can
/// would take a processor away from the work that is being waited for.
const STEPS: f64 = 10.0;

pub fn busy(ui: &mut Ui) -> Response {
    let side = ui.spacing().interact_size.y;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::new(egui::Role::ProgressIndicator));
    busy_in(ui, rect);
    response
}

pub fn busy_in(ui: &Ui, rect: Rect) {
    let wait = std::time::Duration::from_secs_f64(1.0 / STEPS);
    ui.ctx().request_repaint_after(wait);
    let turn = (ui.input(|i| i.time) * STEPS).floor() / STEPS * std::f64::consts::TAU;
    let radius = rect.width().min(rect.height()) / 2.0 - 2.0;
    let points = (0..=20)
        .map(|i| {
            let a = turn as f32 + i as f32 / 20.0 * 4.2;
            rect.center() + radius * pos2(a.cos(), a.sin()).to_vec2()
        })
        .collect();
    let line = Stroke::new(2.0, ui.visuals().strong_text_color());
    ui.painter().add(PathShape::line(points, line));
}
