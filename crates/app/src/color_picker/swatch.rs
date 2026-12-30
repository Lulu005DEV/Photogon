//! The color box: a swatch that shows a color and opens the Color Picker.

use egui::containers::menu::{MenuButton, MenuConfig};
use egui::{
    Color32, Painter, PopupCloseBehavior, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, vec2,
};
use photogon_core::Rgba8;

use super::state;
use crate::theme;

/// Paints a color. A see-through one shows over squares in its right half.
pub fn fill(painter: &Painter, rect: Rect, c: Rgba8) {
    let solid = Color32::from_rgb(c[0], c[1], c[2]);
    painter.rect_filled(rect, 2.0, solid);
    if c[3] < 255 {
        let half = Rect::from_min_max(rect.center_top(), rect.right_bottom());
        painter.rect_filled(half, 0.0, Color32::WHITE);
        let side = (half.height() / 3.0).max(3.0);
        let clip = painter.with_clip_rect(half.intersect(painter.clip_rect()));
        for i in 0..(half.width() / side).ceil() as i32 {
            for j in (i % 2..3).step_by(2) {
                let at = half.min + vec2(i as f32 * side, j as f32 * side);
                let square = Rect::from_min_size(at, vec2(side, side));
                clip.rect_filled(square, 0.0, Color32::from_gray(190));
            }
        }
        let see = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
        painter.rect_filled(half, 0.0, see);
    }
    let edge = Stroke::new(1.0, theme::border());
    painter.rect_stroke(rect, 2.0, edge, StrokeKind::Inside);
}

fn draw(ui: &mut Ui, name: &str, color: &mut Rgba8, with_alpha: bool) -> Response {
    let size = vec2(ui.spacing().interact_size.x, ui.spacing().interact_size.y);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, name));
    // The name keeps two boxes in one row apart; the place in the interface
    // does the rest.
    let owner = ui.scope_id().with(("color-box", name));
    if response.clicked() {
        state::open(ui.ctx(), owner, name, *color, with_alpha);
    }
    if state::deliver(ui.ctx(), owner, color) {
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        fill(ui.painter(), rect, *color);
        let edge = if response.hovered() || response.has_focus() {
            Stroke::new(1.5, theme::accent())
        } else {
            Stroke::new(1.0, theme::text_dim())
        };
        ui.painter()
            .rect_stroke(rect, 2.0, edge, StrokeKind::Inside);
    }
    response
}

/// A box for a color with an opacity of its own. `name` is what it is for:
/// it is the picker's title and what a screen reader says.
pub fn color_box(ui: &mut Ui, name: &str, color: &mut Rgba8) -> Response {
    draw(ui, name, color, true)
}

/// A box for a color that is always solid.
pub fn solid_box(ui: &mut Ui, name: &str, color: &mut Rgba8) -> Response {
    draw(ui, name, color, false)
}

/// A solid color kept as three bytes.
pub fn rgb_box(ui: &mut Ui, name: &str, color: &mut [u8; 3]) -> Response {
    let mut c = [color[0], color[1], color[2], 255];
    let response = draw(ui, name, &mut c, false);
    if response.changed() {
        *color = [c[0], c[1], c[2]];
    }
    response
}

/// A solid color kept as three numbers from 0 to 1.
pub fn unit_box(ui: &mut Ui, name: &str, color: &mut [f32; 3]) -> Response {
    let [r, g, b] = color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    let mut c = [r, g, b, 255];
    let response = draw(ui, name, &mut c, false);
    if response.changed() {
        *color = [0, 1, 2].map(|i| f32::from(c[i]) / 255.0);
    }
    response
}

/// A button that opens a box of controls. It stays open while they are used,
/// and while the Color Picker is open for one of them.
pub fn popup(ui: &mut Ui, text: &str, body: impl FnOnce(&mut Ui)) {
    let close = if state::is_open(ui.ctx()) {
        PopupCloseBehavior::IgnoreClicks
    } else {
        PopupCloseBehavior::CloseOnClickOutside
    };
    MenuButton::new(text)
        .config(MenuConfig::new().close_behavior(close))
        .ui(ui, body);
}
