//! Levels: the histogram with its three sliders, and the output range.

use egui::{Color32, DragValue, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use photogon_core::adjust::LevelsChannel;

use super::{curve, named};
use crate::theme;

const STRIP: f32 = 14.0;

/// Where the midtone slider stands between black and white, 0 to 1.
fn middle(gamma: f32) -> f32 {
    0.5f32.powf(gamma)
}

fn gamma_at(t: f32) -> f32 {
    let g = t.clamp(0.001, 0.999).ln() / 0.5f32.ln();
    g.clamp(0.1, 9.99)
}

/// Triangles to drag along a strip; gives back the one held and its place.
fn sliders(ui: &mut Ui, name: &str, width: f32, stops: &[(f32, Color32)]) -> Option<(usize, f32)> {
    let (area, response) = ui.allocate_exact_size(vec2(width, STRIP), Sense::drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, name));
    for &(at, color) in stops {
        let x = area.left() + at * width;
        let points = vec![
            pos2(x, area.top()),
            pos2(x + 5.0, area.bottom() - 4.0),
            pos2(x - 5.0, area.bottom() - 4.0),
        ];
        let edge = Stroke::new(1.0, theme::text());
        ui.painter().add(Shape::convex_polygon(points, color, edge));
    }
    let key = response.id.with("held");
    let at = response.interact_pointer_pos()?;
    let t = ((at.x - area.left()) / width).clamp(0.0, 1.0);
    if response.drag_started() || ui.input(|i| i.pointer.primary_pressed()) {
        let near = |i: &usize| ((stops[*i].0 - t).abs() * 1e4) as i32;
        // Of two in one place, the one that can still move that way.
        let held = (0..stops.len()).min_by_key(|i| (near(i), if t > stops[*i].0 { -1 } else { 1 }));
        ui.data_mut(|d| d.insert_temp(key, held.unwrap_or(0)));
    }
    ui.data(|d| d.get_temp(key)).map(|held| (held, t))
}

fn level(ui: &mut Ui, name: &str, v: &mut u8, low: u8, high: u8) {
    let mut n = i32::from(*v);
    let r = ui.add(DragValue::new(&mut n).range(i32::from(low)..=i32::from(high)));
    named::number(r, name, f64::from(*v));
    *v = n.clamp(0, 255) as u8;
}

/// The graph and its sliders; `color` is the channel's, if it has one.
pub fn editor(
    ui: &mut Ui,
    c: &mut LevelsChannel,
    counts: Option<&[u32; 256]>,
    color: Option<Color32>,
) {
    let width = ui.available_width().clamp(150.0, 256.0);
    let (area, _) = ui.allocate_exact_size(vec2(width, 100.0), Sense::hover());
    ui.painter()
        .rect_filled(area, theme::CORNER_SMALL, theme::surround());
    if let Some(counts) = counts {
        curve::bars(ui, area, counts, color);
    }
    ui.spacing_mut().item_spacing.y = 3.0;
    let (black, white) = (f32::from(c.black), f32::from(c.white));
    let mid = black + (white - black) * middle(c.gamma);
    let stops = [
        (black / 255.0, Color32::BLACK),
        (mid / 255.0, Color32::from_gray(128)),
        (white / 255.0, Color32::WHITE),
    ];
    if let Some((held, t)) = sliders(ui, "Input Levels sliders", width, &stops) {
        let v = (t * 255.0).round();
        match held {
            0 => c.black = v.clamp(0.0, white - 1.0) as u8,
            1 => c.gamma = gamma_at((v - black) / (white - black).max(1.0)),
            _ => c.white = v.clamp(black + 1.0, 255.0) as u8,
        }
    }
    ui.allocate_ui(vec2(width, 22.0), |ui| {
        ui.columns(3, |cols| {
            let top = c.white.saturating_sub(1);
            level(&mut cols[0], "Input black", &mut c.black, 0, top);
            cols[1].vertical_centered(|ui| {
                let before = f64::from(c.gamma);
                let field = DragValue::new(&mut c.gamma).range(0.1..=9.99).speed(0.01);
                named::number(ui.add(field.fixed_decimals(2)), "Midtones", before);
            });
            cols[2].with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                let low = c.black.saturating_add(1);
                level(ui, "Input white", &mut c.white, low, 255);
            });
        });
    });
    ui.add_space(4.0);
    ui.label("Output Levels:");
    ramp(ui, width);
    let stops = [
        (f32::from(c.out_black) / 255.0, Color32::BLACK),
        (f32::from(c.out_white) / 255.0, Color32::WHITE),
    ];
    if let Some((held, t)) = sliders(ui, "Output Levels sliders", width, &stops) {
        let v = (t * 255.0).round() as u8;
        *(if held == 0 {
            &mut c.out_black
        } else {
            &mut c.out_white
        }) = v;
    }
    ui.allocate_ui(vec2(width, 22.0), |ui| {
        ui.columns(2, |cols| {
            level(&mut cols[0], "Output black", &mut c.out_black, 0, 255);
            cols[1].with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                level(ui, "Output white", &mut c.out_white, 0, 255);
            });
        });
    });
}

/// A histogram with one slider under it, for Threshold. True when `at`, 0 to
/// 1, was moved.
pub fn one_stop(ui: &mut Ui, name: &str, at: &mut f32, counts: Option<&[u32; 256]>) -> bool {
    let width = ui.available_width().clamp(150.0, 256.0);
    let (area, _) = ui.allocate_exact_size(vec2(width, 100.0), Sense::hover());
    ui.painter()
        .rect_filled(area, theme::CORNER_SMALL, theme::surround());
    if let Some(counts) = counts {
        curve::bars(ui, area, counts, None);
    }
    let x = area.left() + *at * width;
    let line = Stroke::new(1.0, theme::accent());
    ui.painter().vline(x, area.y_range(), line);
    match sliders(ui, name, width, &[(*at, Color32::WHITE)]) {
        Some((_, t)) => {
            *at = t;
            true
        }
        None => false,
    }
}

/// Black to white.
fn ramp(ui: &mut Ui, width: f32) {
    let (area, _) = ui.allocate_exact_size(vec2(width, 12.0), Sense::hover());
    let steps = 64;
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let x = area.left() + t * width;
        let bar = Rect::from_min_max(
            pos2(x, area.top()),
            pos2(x + width / steps as f32 + 0.5, area.bottom()),
        );
        let gray = Color32::from_gray((t * 255.0 / (1.0 - 1.0 / steps as f32)).min(255.0) as u8);
        ui.painter().rect_filled(bar.intersect(area), 0.0, gray);
    }
    let edge = Stroke::new(1.0, theme::border());
    ui.painter()
        .rect_stroke(area, 0.0, edge, egui::StrokeKind::Outside);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_midtone_slider_and_gamma_agree() {
        for g in [0.1, 0.5, 1.0, 2.2, 9.0] {
            assert!((gamma_at(middle(g)) - g).abs() < 0.01, "{g}");
        }
        assert!((middle(1.0) - 0.5).abs() < 1e-6);
    }
}
