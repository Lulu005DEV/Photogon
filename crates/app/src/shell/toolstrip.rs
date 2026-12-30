//! The tool strip: one button for each group of tools, with the rest of the
//! group in a flyout, and the foreground and background colours at the bottom.

use egui::{
    Id, Popup, Rect, RectAlign, Response, ScrollArea, Sense, SetOpenCommand, Shape, Stroke, Ui,
    vec2,
};

use super::flyout::{self, choose, tip};
use super::{hover, strip_foot};
use crate::app::PhotogonApp;
use crate::icons;
use crate::theme;
use crate::tools::Tool;
use crate::tools::groups::{self, Group};

/// Height kept for the double arrow above the tools.
const ARROW: f32 = 16.0;

/// The panel width that suits the arrangement.
pub fn width(app: &PhotogonApp) -> f32 {
    if app.settings.toolbar.one_column {
        46.0
    } else {
        78.0
    }
}

fn button_size(height: f32, count: usize, columns: usize) -> f32 {
    let rows = count.div_ceil(columns) as f32;
    // One long column has to get by with less in a low window.
    let least = if columns == 1 { 16.0 } else { 22.0 };
    ((height - 8.0) / rows - 2.0).clamp(least, 30.0)
}

/// The corner mark that says there are more tools behind this one.
fn corner(ui: &Ui, rect: Rect, on: bool) {
    let c = rect.right_bottom() - vec2(3.0, 3.0);
    let points = vec![c, c + vec2(-5.5, 0.0), c + vec2(0.0, -5.5)];
    let color = if on {
        theme::text_strong()
    } else {
        theme::text()
    };
    ui.painter()
        .add(Shape::convex_polygon(points, color, Stroke::NONE));
}

/// How far the flyout sits from the button it belongs to.
const GAP: f32 = 4.0;

/// Where a flyout hangs from: the button's row, out to the edge of the strip,
/// so a flyout never covers the button beside it.
fn side(ui: &Ui, button: &Response) -> Rect {
    let r = button.rect;
    Rect::from_min_max(
        r.min,
        egui::pos2(ui.clip_rect().right().max(r.right()), r.max.y),
    )
}

fn group_button(app: &mut PhotogonApp, ui: &mut Ui, group: &Group, size: f32) {
    let face = groups::face(group, app.tools.current, &app.tools.last_in_group);
    let usable = face.available();
    let selected = app.tools.current == face;
    let tip = tip(app, face);
    let response: Response = ui
        .add_enabled_ui(usable, |ui| {
            icons::button(ui, face.icon(), &tip, selected, size)
        })
        .inner;
    if response.double_clicked()
        && let Some(tab) = app.tab_mut()
    {
        match face {
            Tool::Hand => tab.view.fill_window(),
            Tool::Zoom => tab.view.actual_size(),
            _ => {}
        }
    }
    if group.tools.len() < 2 {
        if response.clicked() {
            choose(app, ui.ctx(), face);
        }
        return;
    }
    group_flyout(app, ui, group, face, &response);
}

/// The flyout of a group: it opens when the pointer rests on the button, on a
/// right click, or when the button is held down. A mark in the corner says
/// that there is more. Without the first of these a click on it opens the
/// flyout, too; with it the mark is part of the button.
fn group_flyout(
    app: &mut PhotogonApp,
    ui: &mut Ui,
    group: &Group,
    face: Tool,
    response: &Response,
) {
    let hovers = app.settings.look.hover_groups;
    let selected = app.tools.current == face;
    if hovers {
        corner(ui, response.rect, selected);
    }
    let more = !hovers && more(ui, group, response, selected);
    let held = flyout::track(ui, response);
    // The click that ends a hold does not choose the face tool.
    let chosen = response.clicked() && !held.open;
    if chosen {
        choose(app, ui.ctx(), face);
    }
    let rested = hovers.then(|| hover::watch(ui, response)).flatten();
    let command = if held.reached || response.secondary_clicked() {
        Some(SetOpenCommand::Bool(true))
    } else if more {
        Some(SetOpenCommand::Toggle)
    } else if chosen {
        Some(SetOpenCommand::Bool(false))
    } else {
        rested
    };
    let pick = held.open && flyout::let_go(ui);
    let tools = group.tools.clone();
    let shown = Popup::menu(response)
        .open_memory(command)
        .anchor(side(ui, response))
        .align(RectAlign::RIGHT_START)
        .gap(GAP)
        .show(|ui| flyout::rows(app, ui, &tools, pick));
    hover::drawn(ui.ctx(), response, shown.map(|s| s.response.rect));
    flyout::settle(ui.ctx(), response);
}

/// The mark in the corner of a button. True when it was clicked.
fn more(ui: &Ui, group: &Group, response: &Response, selected: bool) -> bool {
    corner(ui, response.rect, selected);
    let mark = Rect::from_min_size(
        response.rect.right_bottom() - vec2(11.0, 11.0),
        vec2(11.0, 11.0),
    );
    let id = Id::NULL.with(("flyout", group.name));
    let opener = ui.interact(mark, id, Sense::click());
    opener.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            format!("More {} tools", group.key.name()),
        )
    });
    opener.clicked()
}

pub fn tool_strip(app: &mut PhotogonApp, ui: &mut Ui) {
    let prefs = app.settings.toolbar.clone();
    let (arranged, extras) = groups::arranged(&prefs);
    let columns = if prefs.one_column { 1 } else { 2 };
    double_arrow(app, ui);
    let under = strip_foot::height(prefs.one_column);
    let height = (ui.available_height() - under).max(60.0);
    let count = arranged.len() + usize::from(!extras.is_empty());
    let size = button_size(height, count, columns);
    ScrollArea::vertical().max_height(height).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        ui.spacing_mut().interact_size.y = size;
        for chunk in arranged.chunks(columns) {
            ui.horizontal(|ui| {
                for group in chunk {
                    group_button(app, ui, group, size);
                }
            });
        }
        if !extras.is_empty() {
            extra_tools(app, ui, &extras, size);
        }
    });
    ui.add_space(4.0);
    ui.add_enabled_ui(app.transform.is_none(), |ui| {
        strip_foot::show(app, ui, prefs.one_column);
    });
}

/// Switches between one column of tools and two.
fn double_arrow(app: &mut PhotogonApp, ui: &mut Ui) {
    let one = app.settings.toolbar.one_column;
    let size = vec2(ui.available_width(), ARROW);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let tip = if one {
        "Show the tools in two columns"
    } else {
        "Show the tools in one column"
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    let color = if response.hovered() {
        theme::text()
    } else {
        theme::text_dim()
    };
    let stroke = Stroke::new(1.4, color);
    // The arrows point the way the edge of the strip will move.
    let way = if one { 1.0 } else { -1.0 };
    for x in [-3.0, 2.0] {
        let at = rect.left_center() + vec2(12.0 + x, 0.0);
        let points = [
            vec2(-1.5 * way, -3.0),
            vec2(1.5 * way, 0.0),
            vec2(-1.5 * way, 3.0),
        ];
        let points = points.iter().map(|p| at + *p).collect();
        ui.painter().add(Shape::line(points, stroke));
    }
    if response.on_hover_text(tip).clicked() {
        app.settings.toolbar.one_column = !one;
    }
}

/// The tools that were taken off the strip.
fn extra_tools(app: &mut PhotogonApp, ui: &mut Ui, extras: &[Tool], size: f32) {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Extra Tools"));
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 5.0, theme::hover());
    }
    for i in -1..=1 {
        let at = rect.center() + vec2(i as f32 * 5.0, 0.0);
        painter.circle_filled(at, 1.8, theme::text());
    }
    let tools = extras.to_vec();
    Popup::menu(&response)
        .anchor(side(ui, &response))
        .align(RectAlign::RIGHT_START)
        .gap(GAP)
        .show(|ui| flyout::rows(app, ui, &tools, false));
    response.on_hover_text("Extra Tools: the tools you took off the strip");
}
