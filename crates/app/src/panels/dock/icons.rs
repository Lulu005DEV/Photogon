//! Columns folded to icons, and the panel that opens beside its icon.

use egui::{
    Align2, Area, Context, CursorIcon, FontId, Id, Order, Popup, Rect, ScrollArea, Sense, Ui,
    UiBuilder, pos2, vec2,
};

use super::{drag, float, group, menu};
use crate::app::PhotogonApp;
use crate::icons;
use crate::theme;
use crate::workspace::dragging::Strip;
use crate::workspace::heights::STRIP;
use crate::workspace::layout::{MAX_WIDTH, MIN_WIDTH, PanelId, Side, Spot};
use crate::workspace::layout_ops::Dragged;

const ROW: f32 = 32.0;
const GRIP: f32 = 10.0;
/// Names appear beside the icons from this width up.
const NAMES: f32 = 76.0;

pub fn column(app: &mut PhotogonApp, ui: &mut Ui, side: Side, index: usize, rect: Rect) {
    let groups = app.settings.layout.columns(side)[index].groups.clone();
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ScrollArea::vertical()
            .id_salt(("dock-icons", side, index))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, g) in groups.iter().enumerate() {
                    let spot = Spot::Dock {
                        side,
                        column: index,
                        group: i,
                    };
                    let size = vec2(rect.width(), GRIP + ROW * g.tabs.len() as f32);
                    let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
                    rows(app, ui, spot, &g.tabs, whole);
                }
            });
    });
}

fn rows(app: &mut PhotogonApp, ui: &mut Ui, spot: Spot, tabs: &[PanelId], whole: Rect) {
    let first = tabs[0];
    let grip = Rect::from_min_size(whole.min, vec2(whole.width(), GRIP));
    let id = Id::NULL.with(("dock-icon-grip", first));
    let response = ui.interact(grip, id, Sense::drag());
    let name = format!("Move {} group", first.tab());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    ui.painter()
        .hline(whole.x_range(), whole.top(), (1.0, theme::border()));
    group::dots(ui, grip.center().x, grip.center().y + 1.0, true);
    drag::track(app, &response, spot, Dragged::Group(first));
    let mut drawn = Vec::new();
    for (i, &id) in tabs.iter().enumerate() {
        let top = grip.bottom() + ROW * i as f32;
        let rect = Rect::from_min_size(pos2(whole.left(), top), vec2(whole.width(), ROW));
        row(app, ui, spot, id, rect);
        drawn.push((id, rect));
    }
    app.workspace.geometry.strips.push(Strip {
        spot,
        bar: whole,
        tabs: drawn,
        whole,
        icons: true,
    });
}

fn row(app: &mut PhotogonApp, ui: &mut Ui, spot: Spot, id: PanelId, rect: Rect) {
    let response = ui.interact(
        rect,
        Id::NULL.with(("dock-icon", id)),
        Sense::click_and_drag(),
    );
    let open = app.workspace.flyout == Some(id);
    let name = format!("{} panel", id.tab());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, &name));
    let button = rect.shrink2(vec2(3.0, 1.0));
    if open || response.hovered() {
        let fill = if open {
            theme::accent_deep()
        } else {
            theme::hover()
        };
        ui.painter().rect_filled(button, 4.0, fill);
    }
    let color = if open {
        theme::text_strong()
    } else {
        theme::text()
    };
    let names = rect.width() >= NAMES;
    let middle = if names {
        pos2(rect.left() + 19.0, rect.center().y)
    } else {
        rect.center()
    };
    let icon = Rect::from_center_size(middle, vec2(20.0, 20.0));
    icons::paint_prims(ui.painter(), icon, icons::panel(id), color);
    if names {
        ui.painter().with_clip_rect(button).text(
            pos2(rect.left() + 36.0, rect.center().y),
            Align2::LEFT_CENTER,
            id.tab(),
            FontId::proportional(12.5),
            color,
        );
    }
    if response.clicked() {
        if open {
            app.workspace.flyout = None;
        } else {
            app.open_panel(id);
        }
    }
    response.context_menu(|ui| menu::places(app, ui, id));
    drag::track(app, &response, spot, Dragged::Tab(id));
    if !names {
        response.on_hover_text(id.title());
    }
}

/// The group whose icon was clicked, beside the column. It closes when you
/// click somewhere else.
pub fn flyout(app: &mut PhotogonApp, ctx: &Context) {
    let layout = &app.settings.layout;
    let found = app.workspace.flyout.and_then(|id| layout.find(id));
    let Some((spot @ Spot::Dock { side, column, .. }, _)) = found.filter(|f| layout.is_icon(f.0))
    else {
        app.workspace.flyout = None;
        return;
    };
    let geo = &app.workspace.geometry;
    let strip = geo.columns.iter().find(|c| (c.0, c.1) == (side, column));
    let icon = geo.strips.iter().find(|s| s.spot == spot && s.icons);
    let (Some(&(.., strip)), Some(icon)) = (strip, icon) else {
        return;
    };
    let Some(wish) = layout.group(spot).map(|g| g.height + STRIP) else {
        return;
    };
    let width = layout.columns(side)[column].width;
    let height = wish.min(strip.height() - 8.0).max(STRIP + 60.0);
    let top = icon.bar.top().min(strip.bottom() - height).max(strip.top());
    let left = match side {
        Side::Right => strip.left() - width - 3.0,
        Side::Left => strip.right() + 3.0,
    };
    let rect = Rect::from_min_size(pos2(left.max(0.0), top), vec2(width, height));
    let area = Area::new(Id::NULL.with("panel-flyout"))
        .order(Order::Middle)
        .fixed_pos(rect.min)
        .default_size(rect.size())
        .constrain(false)
        .show(ctx, |ui| {
            ui.set_clip_rect(rect.expand(12.0));
            ui.allocate_rect(rect, Sense::click());
            float::frame(ui, rect);
            group::show(app, ui, spot, rect);
            edges(app, ui, spot, rect);
            float::outline(ui, rect);
        });
    let pressed = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()));
    if let Some(at) = pressed.flatten()
        && app.settings.auto_collapse_icons
        && !strip.contains(at)
        && ctx.layer_id_at(at) != Some(area.response.layer_id)
        && !Popup::is_any_open(ctx)
        && app.dialog.is_none()
    {
        app.workspace.flyout = None;
        ctx.request_repaint();
    }
}

/// Drag the bottom of an open panel for more height, or its far side for a
/// wider column.
fn edges(app: &mut PhotogonApp, ui: &mut Ui, spot: Spot, rect: Rect) {
    let Spot::Dock { side, column, .. } = spot else {
        return;
    };
    let bottom = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 6.0), rect.max);
    let response = ui.interact(bottom, ui.scope_id().with("flyout-bottom"), Sense::drag());
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    if response.dragged()
        && let Some(g) = app.settings.layout.group_mut(spot)
    {
        g.height = (rect.height() - STRIP + response.drag_delta().y).clamp(60.0, 2000.0);
    }
    let (x, way) = match side {
        Side::Right => (rect.left() + 3.0, -1.0),
        Side::Left => (rect.right() - 3.0, 1.0),
    };
    let far = Rect::from_x_y_ranges(x - 3.0..=x + 3.0, rect.top() + STRIP..=rect.bottom());
    let response = ui.interact(far, ui.scope_id().with("flyout-side"), Sense::drag());
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    if response.dragged()
        && let Some(c) = app.settings.layout.columns_mut(side).get_mut(column)
    {
        c.width = (c.width + way * response.drag_delta().x).clamp(MIN_WIDTH, MAX_WIDTH);
    }
}
