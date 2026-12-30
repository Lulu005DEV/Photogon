//! One action in the Actions panel, and what shows while the pointer is on it.

use egui::{Rect, Response, Sense, TextureHandle, Ui, pos2, vec2};
use photogon_core::automate::Action;

use crate::theme;

/// Whether an action is what the search field asks for: by its name, its
/// description or one of its steps.
pub(super) fn matches(action: &Action, wanted: &str) -> bool {
    let wanted = wanted.trim().to_lowercase();
    let has = |text: &str| text.to_lowercase().contains(&wanted);
    wanted.is_empty()
        || has(&action.name)
        || has(&action.description)
        || action.steps.iter().any(|s| has(&s.label()))
}

const TILE: egui::Vec2 = vec2(54.0, 40.0);

/// One action: its picture, its name and how many steps it has. Resting on
/// it shows more.
pub(super) fn row(
    ui: &mut Ui,
    action: &Action,
    picture: Option<&TextureHandle>,
    on: bool,
) -> Response {
    let size = vec2(ui.available_width(), TILE.y + 6.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let name = action.name.as_str();
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    let painter = ui.painter();
    if on || response.hovered() {
        let fill = if on {
            theme::accent_deep()
        } else {
            theme::raised()
        };
        painter.rect_filled(rect, 3.0, fill);
    }
    let frame = Rect::from_min_size(rect.min + vec2(4.0, 3.0), TILE);
    painter.rect_filled(frame, 2.0, theme::hover());
    if let Some(t) = picture {
        let whole = t.resolution_vec2();
        let fit = (TILE / whole).min_elem();
        let place = Rect::from_center_size(frame.center(), whole * fit);
        egui::Image::new((t.id(), place.size())).paint_at(ui, place);
    }
    let left = frame.right() + 8.0;
    let room = rect.right() - left - 4.0;
    let about = if action.description.is_empty() {
        format!("{} steps", action.steps.len())
    } else {
        action.description.clone()
    };
    let lines = [
        (action.name.clone(), 13.0, theme::text(), rect.top() + 6.0),
        (about, 11.0, theme::text_dim(), rect.top() + 25.0),
    ];
    for (text, size, color, y) in lines {
        let mut job =
            egui::text::LayoutJob::simple_singleline(text, egui::FontId::proportional(size), color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        ui.painter().galley(pos2(left, y), galley, color);
    }
    response.on_hover_ui(|ui| about_action(ui, action, picture))
}

/// What shows while the pointer rests on an action.
fn about_action(ui: &mut Ui, action: &Action, picture: Option<&TextureHandle>) {
    ui.strong(&action.name);
    if !action.description.is_empty() {
        ui.label(&action.description);
    }
    if let Some(t) = picture {
        ui.image((t.id(), t.resolution_vec2()));
        ui.weak("On this picture, roughly");
    }
    for (n, step) in action.steps.iter().take(8).enumerate() {
        ui.weak(format!("{}. {}", n + 1, step.label()));
    }
    if action.steps.len() > 8 {
        ui.weak(format!("and {} more", action.steps.len() - 8));
    }
}
