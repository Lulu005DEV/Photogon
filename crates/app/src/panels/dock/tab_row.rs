//! The tabs of a group: a row of rounded tabs, the list of all of them when
//! they do not fit, the panel menu, and the cross of a floating group.

use egui::text::{LayoutJob, TextWrapping};
use egui::{Color32, FontId, Id, Popup, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

use super::{drag, menu, tab_fit};
use crate::app::PhotogonApp;
use crate::theme;
use crate::workspace::layout::{Group, PanelId, Spot};
use crate::workspace::layout_ops::Dragged;

/// The room for the dots at the left.
const GRIP: f32 = 9.0;
const BUTTON: f32 = 22.0;
const FONT: f32 = 12.5;

/// The fill and the ink of a tab. The group used last stands out more.
fn colors(on: bool, hovered: bool, focused: bool) -> (Color32, Color32) {
    match (on, hovered) {
        (true, _) if focused => (theme::hover(), theme::text_strong()),
        (true, _) => (theme::raised(), theme::text()),
        (false, true) => (theme::raised(), theme::text()),
        (false, false) => (Color32::TRANSPARENT, theme::text_dim()),
    }
}

pub fn show(
    app: &mut PhotogonApp,
    ui: &mut Ui,
    spot: Spot,
    group: &Group,
    bar: Rect,
) -> Vec<(PanelId, Rect)> {
    let floating = matches!(spot, Spot::Float(_));
    let buttons = BUTTON * if floating { 2.0 } else { 1.0 };
    let room = bar.width() - GRIP - buttons;
    let painter = ui.painter().clone();
    let text = |id: PanelId, width: f32, color: Color32| {
        let mut job =
            LayoutJob::simple_singleline(id.tab().into(), FontId::proportional(FONT), color);
        job.wrap = TextWrapping::truncate_at_width(width);
        painter.layout_job(job)
    };
    let natural: Vec<f32> = group
        .tabs
        .iter()
        .map(|&id| text(id, f32::INFINITY, theme::text()).size().x + 16.0)
        .collect();
    let active = group.active();
    let front = group.tabs.iter().position(|&t| Some(t) == active);
    let fit = tab_fit::fit(&natural, room, BUTTON, front.unwrap_or(0));
    let focused = app
        .workspace
        .focused_panel
        .is_some_and(|p| group.tabs.contains(&p));
    let mut drawn = Vec::new();
    let mut x = bar.left() + GRIP;
    for &(index, width) in &fit.tabs {
        let id = group.tabs[index];
        let rect = Rect::from_min_size(pos2(x, bar.top()), vec2(width, bar.height()));
        x = rect.right();
        drawn.push((id, rect));
        let response = tab(app, ui, spot, group, id, rect);
        let (fill, color) = colors(active == Some(id), response.hovered(), focused);
        ui.painter()
            .rect_filled(rect.shrink2(vec2(1.0, 3.0)), theme::CORNER, fill);
        let galley = text(id, rect.width() - 10.0, color);
        let at = rect.center() - galley.size() * 0.5;
        ui.painter().galley(at, galley, color);
        // Only when it says more than the tab does.
        if width < natural[index] || id.title() != id.tab() {
            response.on_hover_text(id.title());
        }
    }
    if let Some(id) = active {
        let mut place = Rect::from_min_max(pos2(bar.right() - BUTTON, bar.top()), bar.max);
        if floating {
            close_button(app, ui, id, place);
            place = place.translate(vec2(-BUTTON, 0.0));
        }
        menu_button(app, ui, id, place);
        if fit.listed {
            list_button(app, ui, group, place.translate(vec2(-BUTTON, 0.0)));
        }
    }
    drawn
}

/// Clicking a tab brings it to the front, double-clicking folds the group,
/// and dragging takes the panel somewhere else.
fn tab(
    app: &mut PhotogonApp,
    ui: &mut Ui,
    spot: Spot,
    group: &Group,
    id: PanelId,
    rect: Rect,
) -> egui::Response {
    let response = ui.interact(
        rect,
        Id::NULL.with(("dock-tab", id)),
        Sense::click_and_drag(),
    );
    let on = group.active() == Some(id);
    let name = format!("{} panel", id.tab());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &name));
    let layout = &mut app.settings.layout;
    let opened = Id::NULL.with("dock-tab-opened");
    if response.clicked() {
        let was_folded = group.collapsed;
        layout.show(id);
        if app.workspace.flyout.is_some() && layout.is_icon(spot) {
            app.workspace.flyout = Some(id);
        }
        if was_folded {
            // The second click of a double click must not fold it again.
            let now = ui.input(|i| i.time);
            ui.data_mut(|d| d.insert_temp(opened, now));
        } else if response.double_clicked() && !app.settings.layout.is_icon(spot) {
            let then: Option<f64> = ui.data(|d| d.get_temp(opened));
            if then.is_none_or(|t| ui.input(|i| i.time) - t > 0.6) {
                app.settings.layout.toggle_collapsed(id);
            }
        }
    }
    response.context_menu(|ui| menu::places(app, ui, id));
    let what = if group.tabs.len() == 1 {
        Dragged::Group(id)
    } else {
        Dragged::Tab(id)
    };
    drag::track(app, &response, spot, what);
    response
}

/// All panels of the group by name, for when their tabs do not fit.
fn list_button(app: &mut PhotogonApp, ui: &mut Ui, group: &Group, rect: Rect) {
    let first = group.tabs[0];
    let response = ui.interact(rect, Id::NULL.with(("tab-group", first)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Tab Group"));
    let color = if response.hovered() {
        theme::text()
    } else {
        theme::text_dim()
    };
    let c = rect.center();
    let points = vec![
        c + vec2(-4.0, -2.0),
        c + vec2(0.0, 2.0),
        c + vec2(4.0, -2.0),
    ];
    ui.painter()
        .add(Shape::line(points, Stroke::new(1.4, color)));
    let response = response.on_hover_text("Tab Group: every panel of this group");
    Popup::menu(&response).show(|ui| {
        for &id in &group.tabs {
            let on = group.active() == Some(id);
            if ui.selectable_label(on, id.title()).clicked() {
                app.settings.layout.show(id);
                ui.close();
            }
        }
    });
}

fn menu_button(app: &mut PhotogonApp, ui: &mut Ui, id: PanelId, rect: Rect) {
    let response = ui.interact(rect, Id::NULL.with(("panel-menu", id)), Sense::click());
    let name = format!("{} menu", id.tab());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let color = if response.hovered() {
        theme::text()
    } else {
        theme::text_dim()
    };
    for dy in [-4.0, 0.0, 4.0] {
        let y = rect.center().y + dy;
        let x = rect.center().x;
        ui.painter()
            .hline(x - 6.0..=x + 6.0, y, Stroke::new(1.4, color));
    }
    Popup::menu(&response).show(|ui| menu::show(app, ui, id));
}

fn close_button(app: &mut PhotogonApp, ui: &mut Ui, id: PanelId, rect: Rect) {
    let response = ui.interact(rect, Id::NULL.with(("panel-close", id)), Sense::click());
    let name = format!("Close {} group", id.tab());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let color = if response.hovered() {
        theme::text()
    } else {
        theme::text_dim()
    };
    let c = rect.center();
    for s in [1.0, -1.0] {
        let d = vec2(4.0, 4.0 * s);
        ui.painter()
            .line_segment([c - d, c + d], Stroke::new(1.4, color));
    }
    if response.clicked() {
        app.settings.layout.hide_group(id);
    }
}
