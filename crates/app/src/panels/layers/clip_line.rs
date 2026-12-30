//! Alt-click on the line between two layers makes or releases a clipping mask.

use egui::{CursorIcon, LayerId as Layer, Order, Rect, Sense, Ui, vec2};

use super::row::{EYES, Place};
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};
use crate::theme;

/// How far from the line still counts, in points.
const REACH: f32 = 4.0;

pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui, places: &[Place]) {
    let (alone, at) = ui.input(|i| {
        let alt = i.modifiers.alt && !i.modifiers.command && !i.modifiers.shift;
        (
            alt && !i.pointer.is_decidedly_dragging(),
            i.pointer.latest_pos(),
        )
    });
    let (true, Some(at)) = (alone, at) else {
        return;
    };
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    // Only where the next row down is the layer directly below.
    let pair = places.windows(2).find(|p| {
        (p[1].rect.top() - at.y).abs() <= REACH
            && p[0].rect.x_range().contains(at.x)
            && at.x > p[0].rect.left() + EYES
            && tab.doc.below(p[0].row.id) == Some(p[1].row.id)
    });
    let Some([upper, lower]) = pair else {
        return;
    };
    let line = Rect::from_x_y_ranges(
        lower.rect.left() + EYES..=lower.rect.right(),
        lower.rect.top() - REACH..=lower.rect.top() + REACH,
    );
    let id = upper.row.id;
    let response = ui.interact(line, ui.scope_id().with(("clip", id.0)), Sense::click());
    if !response.hovered() {
        return;
    }
    ui.ctx().set_cursor_icon(CursorIcon::None);
    let front = Layer::new(Order::Tooltip, ui.scope_id().with("clip-cursor"));
    let spot = Rect::from_center_size(at + vec2(2.0, 0.0), vec2(22.0, 22.0));
    let painter = ui.ctx().layer_painter(front);
    painter.rect_filled(spot, 4.0, theme::panel());
    icons::paint(&painter, spot.shrink(3.0), Icon::Clip, theme::accent());
    if response.clicked() {
        tab.edit("Clipping Mask", |doc| doc.toggle_clip(id));
    }
}
