//! What a slider's rail shows: colors, or the part between zero and the
//! handle.

use std::ops::RangeInclusive;

use egui::emath::remap_clamp;
use egui::{Color32, Mesh, Rect, Response, Shape, Ui, pos2, vec2};

/// Paints the rail in colors, and the handle over it again.
pub(super) fn colored(
    ui: &Ui,
    rail: &Response,
    value: f64,
    range: RangeInclusive<f64>,
    colors: &[Color32],
) {
    let radius = rail.rect.height() / 2.5;
    let (across, y) = (rail.rect.x_range().shrink(radius), rail.rect.center().y);
    let area = Rect::from_x_y_ranges(across, y - 3.0..=y + 3.0);
    let last = (colors.len() - 1) as f32;
    let mut mesh = Mesh::default();
    for (i, &c) in colors.iter().enumerate() {
        let x = area.left() + area.width() * i as f32 / last;
        mesh.colored_vertex(pos2(x, area.top()), c);
        mesh.colored_vertex(pos2(x, area.bottom()), c);
        if i > 0 {
            let at = i as u32 * 2;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at, at + 1);
        }
    }
    let paint = ui.painter();
    // Round ends, in the first and the last color.
    for (x, c) in [
        (area.left(), colors[0]),
        (area.right(), colors[colors.len() - 1]),
    ] {
        paint.circle_filled(pos2(x, y), 3.0, c);
    }
    paint.add(Shape::mesh(mesh));
    let (left, right) = (f64::from(across.min), f64::from(across.max));
    let x = remap_clamp(value, range, left..=right) as f32;
    let look = ui.style().interact(rail);
    paint.circle(
        pos2(x, y),
        radius + look.expansion,
        look.bg_fill,
        look.fg_stroke,
    );
}

/// Paints the part of the rail between zero and the handle, and the handle
/// over it again.
pub(super) fn from_zero(ui: &Ui, rail: &Response, value: f64, range: RangeInclusive<f64>) {
    let radius = rail.rect.height() / 2.5;
    let across = rail.rect.x_range().shrink(radius);
    let place = |v: f64| {
        let (left, right) = (f64::from(across.min), f64::from(across.max));
        remap_clamp(v, range.clone(), left..=right) as f32
    };
    let (zero, at, y) = (place(0.0), place(value), rail.rect.center().y);
    let thick = ui.spacing().slider_rail_height / 2.0;
    let fill = Rect::from_min_max(pos2(zero.min(at), y - thick), pos2(zero.max(at), y + thick));
    let (paint, look) = (ui.painter(), ui.style().interact(rail));
    paint.rect_filled(fill, 0.0, ui.visuals().selection.bg_fill);
    let tick = Rect::from_center_size(pos2(zero, y), vec2(1.0, thick * 4.0));
    paint.rect_filled(tick, 0.0, ui.visuals().weak_text_color());
    let handle = pos2(at, y);
    paint.circle(
        handle,
        radius + look.expansion,
        look.bg_fill,
        look.fg_stroke,
    );
}
