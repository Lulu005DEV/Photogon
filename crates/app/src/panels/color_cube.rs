//! The Hue Cube of the Color panel: the two colors at the left, a field of
//! saturation and brightness as large as the panel allows, and the hues at
//! the right.

use egui::{
    Color32, Id, Mesh, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, WidgetInfo, pos2, vec2,
};
use photogon_core::Rgba8;
use photogon_core::color_spaces::{hsb_to_rgb, rgb_to_hsb};

use crate::app::PhotogonApp;
use crate::color_picker::solid_box;
use crate::icons::{self, Icon};
use crate::theme;

const LEFT: f32 = 42.0;
const STRIP: f32 = 16.0;
/// Room for the mark beside the strip.
const MARK: f32 = 8.0;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui, height: f32) {
    let width = ui.available_width();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.vertical(|ui| {
            ui.set_width(LEFT);
            for (name, color) in [
                ("Foreground Color", &mut app.foreground),
                ("Background Color", &mut app.background),
            ] {
                solid_box(ui, name, color).on_hover_text(name);
            }
            if icons::button(ui, Icon::Swap, "Swap colors (X)", false, 22.0).clicked() {
                std::mem::swap(&mut app.foreground, &mut app.background);
            }
        });
        let side = (width - LEFT - STRIP - MARK - 14.0).max(40.0);
        let mut shade = remembered(ui, app.foreground);
        let was = shade;
        field(ui, vec2(side, height), &mut shade);
        hues(ui, height, &mut shade[0]);
        if shade != was {
            app.foreground = hsb_to_rgb(shade);
        }
        ui.data_mut(|d| d.insert_temp(key(), (shade, app.foreground)));
    });
}

fn key() -> Id {
    Id::unique("color-cube")
}

/// Hue, saturation and brightness of a color. A gray or a black keeps the hue
/// that was chosen before.
fn remembered(ui: &Ui, c: Rgba8) -> [f32; 3] {
    let mut now = rgb_to_hsb(c);
    let last = ui.data(|d| d.get_temp::<([f32; 3], Rgba8)>(key()));
    let Some((kept, color)) = last else {
        return now;
    };
    if color[..3] == c[..3] {
        return kept;
    }
    if now[1] <= 0.0 {
        now[0] = kept[0];
    }
    now
}

fn pressed_at(response: &Response) -> Option<Pos2> {
    let down = response.is_pointer_button_down_on() || response.clicked();
    response.interact_pointer_pos().filter(|_| down)
}

fn paint(parts: [f32; 3]) -> Color32 {
    let [r, g, b, _] = hsb_to_rgb(parts);
    Color32::from_rgb(r, g, b)
}

/// A sheet of colors, worked out at its corners and mixed in between.
fn sheet(rect: Rect, across: u32, down: u32, color: impl Fn(f32, f32) -> Color32) -> Shape {
    let mut mesh = Mesh::default();
    for y in 0..=down {
        for x in 0..=across {
            let (u, v) = (x as f32 / across as f32, y as f32 / down as f32);
            let at = rect.min + rect.size() * vec2(u, v);
            mesh.colored_vertex(at, color(u, v));
        }
    }
    for y in 0..down {
        for x in 0..across {
            let i = y * (across + 1) + x;
            mesh.add_triangle(i, i + 1, i + across + 1);
            mesh.add_triangle(i + 1, i + across + 1, i + across + 2);
        }
    }
    Shape::mesh(mesh)
}

fn field(ui: &mut Ui, size: egui::Vec2, shade: &mut [f32; 3]) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, "Saturation and brightness"));
    if let Some(at) = pressed_at(&response) {
        let t = ((at - rect.min) / rect.size()).clamp(vec2(0.0, 0.0), vec2(1.0, 1.0));
        (shade[1], shade[2]) = (t.x * 100.0, (1.0 - t.y) * 100.0);
    }
    let hue = shade[0];
    let painter = ui.painter_at(rect);
    painter.add(sheet(rect, 16, 16, |u, v| {
        paint([hue, u * 100.0, (1.0 - v) * 100.0])
    }));
    let at = pos2(
        rect.left() + shade[1] / 100.0 * rect.width(),
        rect.bottom() - shade[2] / 100.0 * rect.height(),
    );
    painter.circle_stroke(at, 5.5, Stroke::new(2.5, Color32::from_black_alpha(160)));
    painter.circle_stroke(at, 5.5, Stroke::new(1.3, Color32::WHITE));
}

fn hues(ui: &mut Ui, height: f32, hue: &mut f32) {
    let size = vec2(STRIP + MARK, height);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, "Hue of the foreground color"));
    if let Some(at) = pressed_at(&response) {
        let t = ((at.y - rect.top()) / height).clamp(0.0, 1.0);
        *hue = ((1.0 - t) * 360.0).min(359.9);
    }
    let strip = Rect::from_min_size(rect.min, vec2(STRIP, height));
    ui.painter().add(sheet(strip, 1, 36, |_, v| {
        paint([(1.0 - v) * 360.0, 100.0, 100.0])
    }));
    let y = rect.bottom() - *hue / 360.0 * height;
    let x = strip.right() + 1.0;
    let points = vec![pos2(x, y), pos2(x + 6.0, y - 4.5), pos2(x + 6.0, y + 4.5)];
    ui.painter()
        .add(Shape::convex_polygon(points, theme::text(), Stroke::NONE));
}
