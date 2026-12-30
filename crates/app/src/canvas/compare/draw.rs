//! The two pictures on the canvas, and the divider between them.

use egui::{
    Align2, Color32, CursorIcon, FontId, Id, Painter, Pos2, Rect, Response, Role, Sense, Stroke,
    Ui, WidgetInfo, pos2, vec2,
};
use photogon_core::Document;

use super::{Compare, Layout};
use crate::canvas::picture;
use crate::canvas::view::View;
use crate::theme;

/// The ends of the divider.
fn divider(area: Rect, c: &Compare) -> [Pos2; 2] {
    if c.layout == Layout::TopBottom {
        let y = area.top() + area.height() * c.split;
        [pos2(area.left(), y), pos2(area.right(), y)]
    } else {
        let x = area.left() + area.width() * c.split;
        [pos2(x, area.top()), pos2(x, area.bottom())]
    }
}

/// Lets the divider be dragged. True while Quick Compare is on for the
/// picture shown, so the tools leave the canvas alone.
pub fn input(
    compare: Option<&mut Compare>,
    tab: u64,
    ui: &mut Ui,
    (area, canvas): (Rect, &Response),
) -> bool {
    let Some(c) = compare.filter(|c| c.tab == tab) else {
        return false;
    };
    if canvas.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if canvas.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    if c.layout == Layout::Single {
        return true;
    }
    let across = c.layout == Layout::LeftRight;
    let [a, b] = divider(area, c);
    let zone = Rect::from_min_max(a, b).expand(7.0).intersect(area);
    let response = ui.interact(zone, Id::NULL.with("quick-compare-divider"), Sense::drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, "Quick Compare divider"));
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(if across {
            CursorIcon::ResizeHorizontal
        } else {
            CursorIcon::ResizeVertical
        });
    }
    if response.dragged()
        && let Some(p) = response.interact_pointer_pos()
    {
        let at = if across {
            (p.x - area.left()) / area.width().max(1.0)
        } else {
            (p.y - area.top()) / area.height().max(1.0)
        };
        c.split = at.clamp(0.02, 0.98);
    }
    true
}

/// Draws the "before" picture over its part of the canvas, the divider and
/// the labels.
pub fn draw(
    painter: &Painter,
    area: Rect,
    view: View,
    checker: &crate::canvas::checker::Checker,
    compare: &Compare,
    before: &Document,
) {
    let [a, b] = divider(area, compare);
    let part = match compare.layout {
        Layout::Single if compare.before => area,
        Layout::Single => Rect::NOTHING,
        _ => Rect::from_min_max(area.min, b),
    };
    if part.is_positive() {
        let side = painter.with_clip_rect(part);
        side.rect_filled(part, 0.0, theme::surround());
        let boards = picture::boards(before);
        let size = (before.width, before.height);
        picture::paint(&side, view, checker, &compare.cache, (size, &boards));
    }
    let top = area.top() + 10.0;
    if compare.layout == Layout::Single {
        let name = if compare.before { "Before" } else { "After" };
        let middle = pos2(area.center().x, top);
        label(painter, name, middle, Align2::CENTER_TOP);
        return;
    }
    let line = Stroke::new(2.0, Color32::WHITE);
    painter.line_segment([a, b], line);
    painter.circle(a + (b - a) * 0.5, 9.0, theme::panel(), line);
    if compare.layout == Layout::LeftRight {
        let left = pos2((a.x - 8.0).max(area.left() + 40.0), top);
        label(painter, "Before", left, Align2::RIGHT_TOP);
        label(painter, "After", pos2(a.x + 8.0, top), Align2::LEFT_TOP);
    } else {
        let x = area.center().x;
        let above = pos2(x, (a.y - 16.0).max(area.top() + 30.0));
        label(painter, "Before", above, Align2::CENTER_BOTTOM);
        label(painter, "After", pos2(x, a.y + 16.0), Align2::CENTER_TOP);
    }
}

fn label(painter: &Painter, text: &str, at: egui::Pos2, anchor: Align2) {
    let galley =
        painter.layout_no_wrap(text.to_owned(), FontId::proportional(12.0), Color32::WHITE);
    let rect = anchor
        .anchor_size(at, galley.size())
        .expand2(vec2(6.0, 3.0));
    painter.rect_filled(rect, 3.0, Color32::from_black_alpha(170));
    painter.galley(rect.min + vec2(6.0, 3.0), galley, Color32::WHITE);
}
