//! The color field and the vertical slider beside it.

use egui::{
    Color32, ColorImage, Context, Image, Pos2, Rect, Response, Sense, Shape, Stroke,
    TextureOptions, Ui, WidgetInfo, pos2, vec2,
};
use photogon_core::Rgba8;
use photogon_core::color_spaces::{hsb_to_rgb, lab_to_rgb, web_safe};

use super::shade::{Axis, Shade};
use super::state::{Drawn, Open};
use crate::theme;

pub const SIDE: f32 = 256.0;
const STRIP: f32 = 20.0;
/// Room for the marks on both sides of the slider.
const MARK: f32 = 9.0;

/// The colour three components of one space make.
fn mixed(axis: Axis, parts: [f32; 3]) -> Rgba8 {
    match axis as usize / 3 {
        0 => hsb_to_rgb(parts),
        1 => {
            let [r, g, b] = parts.map(|v| v.round() as u8);
            [r, g, b, 255]
        }
        _ => lab_to_rgb(parts).0,
    }
}

fn along(axis: Axis, t: f32) -> f32 {
    let (low, high) = axis.range();
    low + (high - low) * t
}

fn portion(axis: Axis, v: f32) -> f32 {
    let (low, high) = axis.range();
    ((v - low) / (high - low)).clamp(0.0, 1.0)
}

fn load(ctx: &Context, slot: &mut Option<Drawn>, key: String, make: impl FnOnce() -> ColorImage) {
    if slot.as_ref().is_some_and(|d| d.key == key) {
        return;
    }
    let texture = ctx.load_texture("color-picker", make(), TextureOptions::LINEAR);
    *slot = Some(Drawn { key, texture });
}

fn field_image(shade: &Shade, axis: Axis, web: bool) -> ColorImage {
    // Lab takes longer to work out, and is smooth enough at half the size.
    let side = if axis as usize / 3 == 2 { 96 } else { 192 };
    let (across, up) = axis.field();
    let mut parts = [0.0; 3];
    parts[axis as usize % 3] = shade.get(axis);
    let mut bytes = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        parts[up as usize % 3] = along(up, 1.0 - (y as f32 + 0.5) / side as f32);
        for x in 0..side {
            parts[across as usize % 3] = along(across, (x as f32 + 0.5) / side as f32);
            let c = mixed(axis, parts);
            bytes.extend(if web { web_safe(c) } else { c });
        }
    }
    ColorImage::from_rgba_unmultiplied([side, side], &bytes)
}

fn strip_image(shade: &Shade, axis: Axis, web: bool) -> ColorImage {
    let steps = 256;
    let bytes: Vec<u8> = (0..steps)
        .flat_map(|y| {
            let mut one = *shade;
            if axis == Axis::Hue {
                one.put(Axis::Saturation, 100.0);
                one.put(Axis::Brightness, 100.0);
            }
            one.put(axis, along(axis, 1.0 - (y as f32 + 0.5) / steps as f32));
            let [r, g, b, _] = one.color();
            let c = [r, g, b, 255];
            if web { web_safe(c) } else { c }
        })
        .collect();
    ColorImage::from_rgba_unmultiplied([1, steps], &bytes)
}

fn pressed_at(response: &Response) -> Option<Pos2> {
    let down = response.is_pointer_button_down_on() || response.clicked();
    response.interact_pointer_pos().filter(|_| down)
}

/// The square field: a click or a drag sets the two components it shows.
pub fn square(ui: &mut Ui, open: &mut Open) {
    let (rect, response) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Slider, true, "Color field"));
    let (axis, web) = (open.kept.axis, open.kept.web_only);
    let (across, up) = axis.field();
    if let Some(at) = pressed_at(&response) {
        let t = ((at - rect.min) / SIDE).clamp(vec2(0.0, 0.0), vec2(1.0, 1.0));
        let (x, y) = (along(across, t.x), along(up, 1.0 - t.y));
        if (open.shade.get(across), open.shade.get(up)) != (x, y) {
            open.shade.put(across, x);
            open.shade.put(up, y);
            open.touch();
        }
    }
    let key = format!("{axis:?} {:.2} {web}", open.shade.get(axis));
    let shade = open.shade;
    load(ui.ctx(), &mut open.field, key, || {
        field_image(&shade, axis, web)
    });
    if let Some(d) = &open.field {
        Image::new((d.texture.id(), rect.size())).paint_at(ui, rect);
    }
    let at = pos2(
        rect.left() + portion(across, open.shade.get(across)) * SIDE,
        rect.bottom() - portion(up, open.shade.get(up)) * SIDE,
    );
    let painter = ui.painter_at(rect);
    painter.circle_stroke(at, 6.0, Stroke::new(2.5, Color32::from_black_alpha(160)));
    painter.circle_stroke(at, 6.0, Stroke::new(1.3, Color32::WHITE));
}

/// The vertical slider for the chosen component.
pub fn slider(ui: &mut Ui, open: &mut Open) {
    let size = vec2(STRIP + 2.0 * MARK, SIDE);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Slider, true, "Color slider"));
    let (axis, web) = (open.kept.axis, open.kept.web_only);
    if let Some(at) = pressed_at(&response) {
        let v = along(axis, 1.0 - ((at.y - rect.top()) / SIDE).clamp(0.0, 1.0));
        if open.shade.get(axis) != v {
            open.shade.put(axis, v);
            open.touch();
        }
    }
    let (across, up) = axis.field();
    let rest = match axis {
        Axis::Hue => (0.0, 0.0),
        _ => (open.shade.get(across), open.shade.get(up)),
    };
    let key = format!("{axis:?} {rest:?} {web}");
    let shade = open.shade;
    load(ui.ctx(), &mut open.strip, key, || {
        strip_image(&shade, axis, web)
    });
    let strip = Rect::from_center_size(rect.center(), vec2(STRIP, SIDE));
    if let Some(d) = &open.strip {
        Image::new((d.texture.id(), strip.size())).paint_at(ui, strip);
    }
    let y = rect.bottom() - portion(axis, open.shade.get(axis)) * SIDE;
    for (x, way) in [(strip.left() - 1.0, -1.0), (strip.right() + 1.0, 1.0)] {
        let points = vec![
            pos2(x, y),
            pos2(x + way * (MARK - 2.0), y - 4.5),
            pos2(x + way * (MARK - 2.0), y + 4.5),
        ];
        ui.painter()
            .add(Shape::convex_polygon(points, theme::text(), Stroke::NONE));
    }
}
