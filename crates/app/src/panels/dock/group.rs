//! One group: its row of tabs with the panel menu at the right, and the
//! contents of the tab in front.

use egui::{Id, Rect, Sense, Ui, pos2, vec2};

use super::{contents, drag, tab_row};
use crate::app::PhotogonApp;
use crate::theme;
use crate::workspace::dragging::Strip;
use crate::workspace::heights::STRIP;
use crate::workspace::layout::{Group, Spot};
use crate::workspace::layout_ops::Dragged;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui, spot: Spot, rect: Rect) {
    let Some(group) = app.settings.layout.group(spot).cloned() else {
        return;
    };
    let Some(active) = group.active() else {
        return;
    };
    let bar = Rect::from_min_size(rect.min, vec2(rect.width(), STRIP));
    card(ui, rect);
    if ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(rect) {
        app.workspace.focused_panel = Some(active);
    }
    if app.workspace.scroll_to_panel == Some(active) {
        app.workspace.scroll_to_panel = None;
        ui.scroll_to_rect(rect, None);
    }
    strip(app, ui, spot, &group, bar);
    let tabs = tab_row::show(app, ui, spot, &group, bar);
    app.workspace.geometry.strips.push(Strip {
        spot,
        bar,
        tabs,
        whole: rect,
        icons: false,
    });
    let inside = Rect::from_min_max(pos2(rect.left(), bar.bottom()), rect.max);
    // Read again: a click on a tab counts in this same frame.
    let now = app.settings.layout.group(spot);
    let front = now.filter(|g| !g.collapsed).and_then(Group::active);
    if let Some(id) = front.filter(|_| inside.height() > 8.0) {
        contents::show(app, ui, id, inside);
    }
}

/// A group lies on the dock like a card.
fn card(ui: &Ui, rect: Rect) {
    let card = rect.shrink2(vec2(2.0, 0.0));
    ui.painter()
        .rect_filled(card, theme::CORNER_LARGE, theme::panel());
}

/// The bar behind the tabs. Its empty part and the dots at its left move the
/// whole group; a double click folds it.
fn strip(app: &mut PhotogonApp, ui: &mut Ui, spot: Spot, group: &Group, bar: Rect) {
    let first = group.tabs[0];
    let id = Id::NULL.with(("dock-strip", first, matches!(spot, Spot::Float(_))));
    let response = ui.interact(bar, id, Sense::click_and_drag());
    let name = format!("Move {} group", first.tab());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    dots(ui, bar.left() + 4.5, bar.center().y, false);
    if response.double_clicked() {
        app.settings.layout.toggle_collapsed(first);
    }
    drag::track(app, &response, spot, Dragged::Group(first));
}

/// Six small dots: the place to hold a group by.
pub fn dots(ui: &Ui, x: f32, y: f32, sideways: bool) {
    for a in [-3.5, 0.0, 3.5] {
        for b in [-1.5, 1.5] {
            let at = if sideways { vec2(a, b) } else { vec2(b, a) };
            let color = theme::text_dim().gamma_multiply(0.7);
            ui.painter().circle_filled(pos2(x, y) + at, 0.8, color);
        }
    }
}
