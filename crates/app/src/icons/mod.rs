//! Original line icons, all drawn on one grid of 24 by 24 with lines of one
//! weight, round ends and round corners.

mod adjust;
mod adjust_new;
mod draw;
pub mod liquify;
mod panels;
pub mod paths;
#[macro_use]
mod set_more;
#[macro_use]
mod set_tools;
mod set;
mod smooth;
pub mod typing;

pub use adjust::{
    BEFORE, CLIP, CURVE_POINTS, GRID, ON_IMAGE, RESET, SPLIT_ACROSS, SPLIT_CROSS, SPLIT_DOWN,
    adjustment, adjustment_of,
};
pub use draw::{Prim, paint_prims};
pub use panels::panel;
pub use set::Icon;

use egui::{Color32, Painter, Rect, Response, Sense, Ui, vec2};

use crate::theme;

/// The point of a pen, in two sweeps that meet in a sharp tip.
const NIB: Prim = Prim::Curve(&[
    (8.6, 17.4),
    (6.2, 12.6),
    (8.6, 7.8),
    (12.0, 2.8),
    (12.0, 2.8),
    (15.4, 7.8),
    (17.8, 12.6),
    (15.4, 17.4),
]);

pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    paint_prims(painter, rect, icon.prims(), color);
}

/// A picture that is not a button.
pub fn mark(ui: &mut Ui, icon: Icon, side: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    paint(ui.painter(), rect, icon, theme::text_dim());
}

/// A square icon button with a tooltip and an accessible name.
pub fn button(ui: &mut Ui, icon: Icon, tip: &str, selected: bool, size: f32) -> Response {
    prim_button(ui, icon.prims(), tip, selected, size)
}

/// The same, for a picture that is not in the main set.
pub fn prim_button(ui: &mut Ui, prims: &[Prim], tip: &str, selected: bool, size: f32) -> Response {
    let enabled = ui.is_enabled();
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, tip));
    if ui.is_rect_visible(rect) {
        let fill = if selected {
            theme::accent_deep()
        } else if response.hovered() && enabled {
            theme::hover()
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, theme::CORNER, fill);
        let color = match (enabled, selected) {
            (false, _) => theme::text_dim().gamma_multiply(0.45),
            (true, true) => theme::text_strong(),
            (true, false) => theme::text(),
        };
        paint_prims(ui.painter(), rect.shrink(size * 0.17), prims, color);
    }
    let tip = crate::settings::keys(tip);
    response
        .on_hover_text(tip.as_str())
        .on_disabled_hover_text(tip)
}

/// An eyedropper with a small plus or minus at its corner.
pub fn signed_dropper(ui: &mut Ui, sign: &str, tip: &str, selected: bool) -> Response {
    let response = button(ui, Icon::Eyedropper, tip, selected, 24.0);
    let corner = response.rect.right_bottom() - vec2(2.0, 1.0);
    let font = egui::FontId::proportional(12.0);
    let color = ui.visuals().text_color();
    ui.painter()
        .text(corner, egui::Align2::RIGHT_BOTTOM, sign, font, color);
    response
}
