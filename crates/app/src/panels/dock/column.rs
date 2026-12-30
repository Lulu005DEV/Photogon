//! One column: the double arrow at its top, its groups, and the borders you
//! drag to change its width and the heights of its groups.

use egui::{CursorIcon, Id, Rect, ScrollArea, Sense, Shape, Stroke, Ui, UiBuilder, pos2, vec2};

use super::{group, icons};
use crate::app::PhotogonApp;
use crate::theme;
use crate::workspace::heights::{self, GAP};
use crate::workspace::layout::{MAX_ICONS, MAX_WIDTH, MIN_ICONS, MIN_WIDTH, Side, Spot};

/// The bar with the double arrow.
const TOP: f32 = 14.0;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui, side: Side, index: usize) {
    let rect = ui.max_rect();
    // Take the whole width, however little is drawn in it.
    ui.expand_to_include_rect(rect);
    app.workspace.geometry.columns.push((side, index, rect));
    let top = Rect::from_min_size(rect.min, vec2(rect.width(), TOP));
    let below = Rect::from_min_max(pos2(rect.left(), top.bottom()), rect.max);
    let folded = app.settings.layout.columns(side)[index].icons;
    if arrow(ui, top, side, index, folded) {
        let c = &mut app.settings.layout.columns_mut(side)[index];
        c.icons = !c.icons;
        app.workspace.flyout = None;
        ui.ctx().request_repaint();
        return;
    }
    if folded {
        icons::column(app, ui, side, index, below);
    } else {
        stack(app, ui, side, index, below);
    }
    width_handle(app, ui, side, index, rect);
}

/// The bar across the top of a column; clicking it folds the column to icons
/// or opens it again. The arrows point the way the panels will go.
fn arrow(ui: &mut Ui, rect: Rect, side: Side, index: usize, folded: bool) -> bool {
    let id = Id::NULL.with(("dock-arrow", side, index));
    let response = ui.interact(rect, id, Sense::click());
    let name = if folded {
        "Expand Panels"
    } else {
        "Collapse to Icons"
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, theme::strip());
    let color = if response.hovered() {
        theme::text()
    } else {
        theme::text_dim()
    };
    let right = (side == Side::Right) != folded;
    let way = if right { 1.0 } else { -1.0 };
    let middle = match side {
        Side::Right => rect.right_center() - vec2(12.0, 0.0),
        Side::Left => rect.left_center() + vec2(12.0, 0.0),
    };
    for dx in [-3.0, 2.0] {
        let tip = middle + vec2(dx + way * 1.5, 0.0);
        let points = vec![tip - vec2(way * 3.0, 3.5), tip, tip - vec2(way * 3.0, -3.5)];
        painter.add(Shape::line(points, Stroke::new(1.3, color)));
    }
    response.on_hover_text(name).clicked()
}

fn stack(app: &mut PhotogonApp, ui: &mut Ui, side: Side, index: usize, rect: Rect) {
    let groups = &app.settings.layout.columns(side)[index].groups;
    let heights = heights::share(groups, rect.height());
    let total: f32 = heights.iter().sum::<f32>() + GAP * heights.len().saturating_sub(1) as f32;
    let mut draw = |ui: &mut Ui, origin: egui::Pos2| {
        let mut y = origin.y;
        for (i, h) in heights.iter().enumerate() {
            let spot = Spot::Dock {
                side,
                column: index,
                group: i,
            };
            let place = Rect::from_min_size(pos2(origin.x, y), vec2(rect.width(), *h));
            group::show(app, ui, spot, place);
            y += h + GAP;
            if i + 1 < heights.len() {
                let gap = Rect::from_min_size(pos2(origin.x, y - GAP), vec2(rect.width(), GAP));
                border(app, ui, (side, index, i), gap, rect.height());
            }
        }
    };
    if total <= rect.height() + 1.0 {
        draw(ui, rect.min);
        return;
    }
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ScrollArea::vertical()
            .id_salt(("dock", side, index))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let (all, _) = ui.allocate_exact_size(vec2(rect.width(), total), Sense::hover());
                draw(ui, all.min);
            });
    });
}

/// The border under group `at.2`; dragging it resizes the groups around it.
fn border(app: &mut PhotogonApp, ui: &mut Ui, at: (Side, usize, usize), gap: Rect, room: f32) {
    let response = ui.interact(
        gap.expand2(vec2(0.0, 1.5)),
        Id::NULL.with(("dock-border", at)),
        Sense::drag(),
    );
    let live = response.hovered() || response.dragged();
    let fill = if live {
        theme::accent_deep()
    } else {
        theme::strip()
    };
    ui.painter().rect_filled(gap, 2.0, fill);
    if live {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    if response.dragged()
        && let Some(c) = app.settings.layout.columns_mut(at.0).get_mut(at.1)
    {
        heights::drag_border(&mut c.groups, room, at.2, response.drag_delta().y);
    }
}

/// The edge nearest the picture; dragging it changes the column's width.
fn width_handle(app: &mut PhotogonApp, ui: &mut Ui, side: Side, index: usize, rect: Rect) {
    let x = match side {
        Side::Right => rect.left(),
        Side::Left => rect.right(),
    };
    let edge = Rect::from_x_y_ranges(x - 4.0..=x + 4.0, rect.y_range()).intersect(rect);
    let id = Id::NULL.with(("dock-width", side, index));
    let response = ui.interact(edge, id, Sense::drag());
    let live = response.hovered() || response.dragged();
    let color = if live {
        theme::accent()
    } else {
        theme::strip()
    };
    ui.painter()
        .vline(x, rect.y_range(), Stroke::new(2.0, color));
    if live {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    let Some(at) = response
        .interact_pointer_pos()
        .filter(|_| response.dragged())
    else {
        return;
    };
    let width = match side {
        Side::Right => rect.right() - at.x,
        Side::Left => at.x - rect.left(),
    };
    if let Some(c) = app.settings.layout.columns_mut(side).get_mut(index) {
        if c.icons {
            c.icon_width = width.clamp(MIN_ICONS, MAX_ICONS);
        } else {
            c.width = width.clamp(MIN_WIDTH, MAX_WIDTH);
        }
    }
}
