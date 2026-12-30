//! Groups in windows of their own: move them by the bar, resize them by the
//! right and bottom edges, fold them with a double click on a tab.

use egui::{Area, Context, CursorIcon, Id, Order, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::group;
use crate::app::PhotogonApp;
use crate::theme;
use crate::workspace::heights::STRIP;
use crate::workspace::layout::Spot;

const EDGE: f32 = 6.0;

pub fn show(app: &mut PhotogonApp, ctx: &Context) {
    for i in 0..app.settings.layout.floats.len() {
        let Some(f) = app.settings.layout.floats.get(i).cloned() else {
            break;
        };
        let Some(first) = f.group.tabs.first() else {
            continue;
        };
        let screen = ctx.content_rect();
        // Whatever the size of the main window, part of the bar can be held.
        let pos = pos2(
            f.pos[0].clamp(60.0 - f.size[0], (screen.right() - 60.0).max(0.0)),
            f.pos[1].clamp(0.0, (screen.bottom() - STRIP).max(0.0)),
        );
        let height = if f.group.collapsed { STRIP } else { f.size[1] };
        let rect = Rect::from_min_size(pos, vec2(f.size[0], height));
        Area::new(Id::NULL.with(("panel-float", first)))
            .order(Order::Middle)
            .current_pos(pos)
            .default_size(rect.size())
            .constrain(false)
            .movable(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(rect.expand(12.0));
                ui.allocate_rect(rect, Sense::click());
                frame(ui, rect);
                group::show(app, ui, Spot::Float(i), rect);
                if !f.group.collapsed {
                    edges(app, ui, i, rect);
                }
                outline(ui, rect);
            });
    }
}

/// The shadow and the fill of a window.
pub fn frame(ui: &Ui, rect: Rect) {
    let shadow = ui.visuals().popup_shadow;
    ui.painter().add(shadow.as_shape(rect, 0));
    ui.painter()
        .rect_filled(rect, theme::CORNER_LARGE, theme::panel());
}

pub fn outline(ui: &Ui, rect: Rect) {
    let stroke = Stroke::new(1.0, theme::border());
    ui.painter()
        .rect_stroke(rect, theme::CORNER_LARGE, stroke, StrokeKind::Outside);
}

fn edges(app: &mut PhotogonApp, ui: &mut Ui, index: usize, rect: Rect) {
    let right = Rect::from_min_max(pos2(rect.right() - EDGE, rect.top() + STRIP), rect.max);
    let bottom = Rect::from_min_max(pos2(rect.left(), rect.bottom() - EDGE), rect.max);
    let corner = Rect::from_min_max(rect.max - vec2(14.0, 14.0), rect.max);
    for (n, (zone, along, icon)) in [
        (right, vec2(1.0, 0.0), CursorIcon::ResizeEast),
        (bottom, vec2(0.0, 1.0), CursorIcon::ResizeSouth),
        (corner, vec2(1.0, 1.0), CursorIcon::ResizeSouthEast),
    ]
    .into_iter()
    .enumerate()
    {
        let id = ui.scope_id().with(("float-edge", n));
        let response = ui.interact(zone, id, Sense::drag());
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(icon);
        }
        if response.dragged()
            && let Some(f) = app.settings.layout.floats.get_mut(index)
        {
            let by = response.drag_delta() * along;
            f.size = [
                (f.size[0] + by.x).clamp(180.0, 2000.0),
                (f.size[1] + by.y).clamp(90.0, 2000.0),
            ];
        }
    }
}
