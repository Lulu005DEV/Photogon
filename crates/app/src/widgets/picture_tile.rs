//! A picture with its name below, to pick from a set.

use egui::{Color32, FontId, Rect, Response, Sense, Stroke, StrokeKind, TextureHandle, Ui};
use egui::{pos2, vec2};

use crate::theme;

/// `texture` may still be on its way. The name's "(basic)" is left to the
/// tooltip.
pub fn picture_tile(
    ui: &mut Ui,
    size: (i32, i32),
    name: &str,
    texture: Option<&TextureHandle>,
    on: bool,
) -> Response {
    let picture = vec2(size.0 as f32, size.1 as f32);
    let (rect, response) = ui.allocate_exact_size(picture + vec2(0.0, 30.0), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, name));
    let area = Rect::from_min_size(rect.min, picture);
    let paint = ui.painter_at(rect.expand(2.0));
    paint.rect_filled(area, 2.0, theme::raised());
    if let Some(t) = texture {
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        paint.image(t.id(), area, whole, Color32::WHITE);
    }
    if on || (enabled && response.hovered()) {
        let edge = Stroke::new(2.0, theme::accent());
        paint.rect_stroke(area, 2.0, edge, StrokeKind::Outside);
    }
    let short = name.trim_end_matches(" (basic)").to_owned();
    let color = ui.visuals().text_color();
    let words = paint.layout(short, FontId::proportional(10.5), color, picture.x);
    paint.galley(area.left_bottom() + vec2(0.0, 3.0), words, Color32::WHITE);
    response.on_hover_text(name)
}
