//! A Blend If slider: black and white stops under a ramp. Alt+drag splits a
//! stop in two, so that the layer fades there instead of stopping short.

use egui::{Color32, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use photogon_core::doc::BlendRange;
use photogon_core::mode::ColorMode;

use crate::theme;

const STOP: f32 = 12.0;

/// The two colors a channel's ramp runs between; channel 0 is gray.
pub fn ends(mode: &ColorMode, channel: usize) -> [[u8; 3]; 2] {
    const DARK: [u8; 3] = [0; 3];
    const PAPER: [u8; 3] = [255; 3];
    match (mode, channel) {
        (ColorMode::Cmyk, 1) => [[0, 170, 230], PAPER],
        (ColorMode::Cmyk, 2) => [[230, 0, 130], PAPER],
        (ColorMode::Cmyk, 3) => [[250, 230, 0], PAPER],
        (ColorMode::Lab, 2) => [[0, 150, 110], [220, 50, 130]],
        (ColorMode::Lab, 3) => [[40, 100, 220], [230, 200, 0]],
        (ColorMode::Cmyk | ColorMode::Lab, _) | (_, 0) => [DARK, PAPER],
        (_, 1) => [DARK, [255, 0, 0]],
        (_, 2) => [DARK, [0, 255, 0]],
        _ => [DARK, [0, 0, 255]],
    }
}

fn values(r: BlendRange) -> [u8; 4] {
    [r.lo, r.lo_soft, r.hi_soft, r.hi]
}

fn range(v: [u8; 4]) -> BlendRange {
    BlendRange {
        lo: v[0],
        lo_soft: v[1],
        hi_soft: v[2],
        hi: v[3],
    }
}

/// Moves stop `held` (0 to 3) to `to`. The two halves of a joined stop move
/// together unless `split`; none passes its neighbors.
pub fn moved(r: BlendRange, held: usize, to: u8, split: bool) -> BlendRange {
    let mut v = values(r);
    let pair = held ^ 1;
    if v[held] == v[pair] && !split {
        let (low, high) = if held < 2 { (0, v[2]) } else { (v[1], 255) };
        v[held] = to.clamp(low, high);
        v[pair] = v[held];
    } else {
        let low = if held == 0 { 0 } else { v[held - 1] };
        let high = if held == 3 { 255 } else { v[held + 1] };
        v[held] = to.clamp(low, high.max(low));
    }
    range(v)
}

/// "0" or, for a split stop, "0 / 40".
fn read(a: u8, b: u8) -> String {
    if a == b {
        a.to_string()
    } else {
        format!("{a} / {b}")
    }
}

fn ramp(ui: &Ui, area: Rect, [from, end]: [[u8; 3]; 2]) {
    let steps = 64;
    for i in 0..steps {
        let t = (i as f32 + 0.5) / steps as f32;
        let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t) as u8;
        let c = [0, 1, 2].map(|i| mix(from[i], end[i]));
        let x = area.left() + area.width() * i as f32 / steps as f32;
        let to = x + area.width() / steps as f32 + 0.5;
        let cell = Rect::from_min_max(pos2(x, area.top()), pos2(to, area.bottom()));
        let color = Color32::from_rgb(c[0], c[1], c[2]);
        ui.painter().rect_filled(cell.intersect(area), 0.0, color);
    }
    // White ends somewhere, even in a light theme.
    let edge = Stroke::new(1.0, theme::border());
    ui.painter()
        .rect_stroke(area, 0.0, edge, egui::StrokeKind::Outside);
}

/// Half a triangle: left or right of `x`.
fn half(ui: &Ui, x: f32, top: f32, left: bool, color: Color32) {
    let side = if left { -5.0 } else { 5.0 };
    let points = vec![
        pos2(x, top),
        pos2(x + side, top + STOP - 3.0),
        pos2(x, top + STOP - 3.0),
    ];
    let edge = Stroke::new(1.0, theme::text());
    ui.painter().add(Shape::convex_polygon(points, color, edge));
}

pub fn show(ui: &mut Ui, name: &str, ends: [[u8; 3]; 2], r: &mut BlendRange) {
    let v = values(*r);
    ui.horizontal(|ui| {
        ui.label(format!("{name}:"));
        ui.weak(format!("{}    {}", read(v[0], v[1]), read(v[2], v[3])));
    });
    let width = ui.available_width().min(300.0);
    let (area, response) = ui.allocate_exact_size(vec2(width, 12.0 + STOP), Sense::drag());
    let bar = Rect::from_min_size(area.min + vec2(6.0, 0.0), vec2(width - 12.0, 12.0));
    response.widget_info(|| {
        let what = format!("{name} blend range");
        egui::WidgetInfo::labeled(egui::Role::Slider, true, what)
    });
    ramp(ui, bar, ends);
    let x = |v: u8| bar.left() + f32::from(v) / 255.0 * bar.width();
    for (i, &value) in v.iter().enumerate() {
        let color = if i < 2 {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        half(ui, x(value), bar.bottom(), i % 2 == 0, color);
    }
    let key = response.id.with("held");
    if let Some(p) = response.interact_pointer_pos() {
        if ui.input(|i| i.pointer.primary_pressed()) {
            // Left of a stop takes its left half, right of it the right one.
            let near = |i: &usize| {
                let side = if i.is_multiple_of(2) { -2.0 } else { 2.0 };
                ((x(v[*i]) + side - p.x).abs() * 100.0) as i32
            };
            let held = (0..4).min_by_key(near).unwrap_or(0);
            ui.data_mut(|d| d.insert_temp(key, held));
        }
        if let Some(held) = ui.data(|d| d.get_temp::<usize>(key)) {
            let t = ((p.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
            let split = ui.input(|i| i.modifiers.alt);
            *r = moved(*r, held, (t * 255.0).round() as u8, split);
        }
    }
    response.on_hover_text(crate::settings::keys(
        "Alt+drag half of a stop to split it, for a soft change",
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_move_together_until_they_are_split() {
        let r = moved(BlendRange::FULL, 0, 60, false);
        assert_eq!((r.lo, r.lo_soft), (60, 60));
        let r = moved(r, 1, 100, true);
        assert_eq!((r.lo, r.lo_soft), (60, 100));
        // Once split, each half moves alone, up to the other.
        let r = moved(r, 0, 180, false);
        assert_eq!((r.lo, r.lo_soft), (100, 100));
        let r = moved(r, 3, 20, false);
        assert_eq!((r.hi_soft, r.hi), (100, 100), "never past black");
        assert_eq!(read(3, 3), "3");
        assert_eq!(read(3, 9), "3 / 9");
    }
}
