//! Brush Tip Shape: every tip as a thumbnail, and under them the settings of
//! the one in hand.

use egui::{Color32, Pos2, ScrollArea, Sense, Shape, Stroke, Ui, vec2};
use photogon_core::paint::tips::{Bundle, Point};
use photogon_core::paint::{BrushSettings, TipKind};

use super::brush_grid;
use super::brush_ui::{percent, pick, slider};
use crate::app::PhotogonApp;
use crate::theme;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let picked = ScrollArea::vertical()
        .id_salt("brush-tips")
        .max_height(170.0)
        .auto_shrink([false, true])
        .show(ui, |ui| brush_grid::show(app, ui, "settings"))
        .inner;
    if let Some((preset, _)) = picked {
        app.use_preset(&preset);
        app.status = format!("{} chosen.", preset.name);
    }
    ui.separator();
    let mut wear = app.tools.wear;
    if let Some(brush) = app.tools.brush_mut() {
        shape(ui, brush, &mut wear);
    }
    app.tools.wear = wear;
}

/// The settings of the tips that change while they paint.
fn special(ui: &mut Ui, b: &mut BrushSettings, wear: &mut f32) {
    match b.tip {
        TipKind::Bristle => {
            let t = &mut b.bristle;
            pick(ui, "Bristle shape", &mut t.shape, &Bundle::ALL);
            percent(ui, "Bristles", &mut t.bristles);
            hundredths(ui, "Bristle length", &mut t.length, (0.25, 5.0));
            hundredths(ui, "Bristle thickness", &mut t.thickness, (0.01, 2.0));
            percent(ui, "Stiffness", &mut t.stiffness);
        }
        TipKind::Erodible => {
            let t = &mut b.erodible;
            pick(ui, "Point shape", &mut t.shape, &Point::ALL);
            percent(ui, "Softness", &mut t.softness);
            let sharpen = egui::Button::new("Sharpen Tip");
            if ui.add_enabled(*wear > 0.0, sharpen).clicked() {
                *wear = 0.0;
            }
        }
        TipKind::Airbrush => {
            let t = &mut b.airbrush;
            percent(ui, "Distortion", &mut t.distortion);
            percent(ui, "Granularity", &mut t.granularity);
            percent(ui, "Spatter Size", &mut t.spatter);
            slider(ui, "Spatter Amount", &mut t.drops, 0.0..=200.0);
        }
        _ => {}
    }
}

/// A share shown in percent that may be more than all.
fn hundredths(ui: &mut Ui, name: &str, value: &mut f32, (low, high): (f32, f32)) {
    let mut shown = *value * 100.0;
    slider(ui, name, &mut shown, low * 100.0..=high * 100.0);
    *value = shown / 100.0;
}

fn shape(ui: &mut Ui, b: &mut BrushSettings, wear: &mut f32) {
    slider(ui, "Brush size", &mut b.size, 1.0..=5000.0);
    let kinds = [
        (TipKind::Round, "Standard"),
        (TipKind::Bristle, "Bristle"),
        (TipKind::Erodible, "Erodible"),
        (TipKind::Airbrush, "Airbrush"),
    ];
    let shown = &kinds[..];
    // Any other tip is a picture or a square, chosen above.
    let mut kind = match b.tip {
        TipKind::Bristle | TipKind::Erodible | TipKind::Airbrush => b.tip,
        _ => TipKind::Round,
    };
    let was = kind;
    pick(ui, "Tip kind", &mut kind, shown);
    if kind != was {
        b.tip = kind;
    }
    special(ui, b, wear);
    ui.horizontal(|ui| {
        ui.checkbox(&mut b.flip_x, "Flip X");
        ui.checkbox(&mut b.flip_y, "Flip Y");
    });
    dial(ui, b);
    slider(ui, "Brush angle", &mut b.angle, -180.0..=180.0);
    percent(ui, "Brush roundness", &mut b.roundness);
    b.roundness = b.roundness.max(0.05);
    if !b.aliased {
        percent(ui, "Brush hardness", &mut b.hardness);
    }
    let mut spacing = b.spacing * 100.0;
    slider(ui, "Brush spacing", &mut spacing, 1.0..=1000.0);
    b.spacing = spacing / 100.0;
}

/// The tip's outline with an arrow: drag round it to turn the tip, or a dot
/// at its side to flatten it.
fn dial(ui: &mut Ui, b: &mut BrushSettings) {
    let (rect, response) = ui.allocate_exact_size(vec2(76.0, 76.0), Sense::click_and_drag());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Angle and roundness"));
    let (middle, radius) = (rect.center(), 28.0);
    let turn = b.angle.to_radians();
    let place = |u: f32, v: f32| -> Pos2 {
        let (sin, cos) = turn.sin_cos();
        middle + vec2(u * cos - v * sin, u * sin + v * cos) * radius
    };
    let dots = [place(0.0, b.roundness), place(0.0, -b.roundness)];
    let flattening = response.id.with("flattening");
    if response.drag_started() || response.clicked() {
        let near = response
            .interact_pointer_pos()
            .is_some_and(|p| dots.iter().any(|d| d.distance(p) < 8.0));
        ui.data_mut(|d| d.insert_temp(flattening, near));
    }
    if let Some(at) = response.interact_pointer_pos() {
        let from = at - middle;
        if ui.data(|d| d.get_temp(flattening)).unwrap_or(false) {
            b.roundness = (from.length() / radius).clamp(0.05, 1.0);
        } else if from.length() > 4.0 {
            b.angle = from.y.atan2(from.x).to_degrees().round();
        }
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, theme::raised());
    let outline = (0..48)
        .map(|i| {
            let (sin, cos) = (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos();
            place(cos, sin * b.roundness)
        })
        .collect();
    let line = Stroke::new(1.5, theme::text());
    painter.add(Shape::closed_line(outline, line));
    let thin = Stroke::new(1.0, theme::text_dim());
    painter.line_segment([place(-1.2, 0.0), place(1.2, 0.0)], thin);
    painter.line_segment([dots[0], dots[1]], thin);
    let arrow = vec![place(1.3, 0.0), place(1.08, 0.12), place(1.08, -0.12)];
    painter.add(Shape::convex_polygon(arrow, theme::accent(), Stroke::NONE));
    for dot in dots {
        painter.circle_filled(dot, 3.0, Color32::WHITE);
    }
}
