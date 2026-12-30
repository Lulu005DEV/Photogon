//! The dock: tabs, groups, borders, icon columns, flyouts and floating groups.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, drag_screen, frames, with_document};
use egui::{Pos2, Rect, pos2, vec2};
use egui_kittest::kittest::Queryable;
use photogon::workspace::layout::{Layout, PanelId as P, Side, Spot};

fn layout(h: &App) -> &Layout {
    &h.state().settings.layout
}

fn rect(h: &App, label: &str) -> Rect {
    h.get_by_label(label).rect()
}

fn tabs(h: &App, column: usize, group: usize) -> Vec<P> {
    layout(h).right[column].groups[group].tabs.clone()
}

/// The part of the tab bar with nothing on it.
fn bare_bar(h: &App, menu: &str) -> Pos2 {
    rect(h, menu).left_center() - vec2(12.0, 0.0)
}

fn double_click(h: &mut App, at: Pos2) {
    for _ in 0..2 {
        common::button(h, at, true);
        h.step();
        common::button(h, at, false);
        h.step();
    }
    frames(h);
}

#[test]
fn a_tab_comes_to_the_front_and_a_double_click_folds_the_group() {
    let mut h = with_document(100, 100);
    assert!(layout(&h).is_front(P::Layers));
    h.get_by_label("Channels panel").click();
    frames(&mut h);
    assert!(layout(&h).is_front(P::Channels));
    assert!(h.query_by_label("New Alpha Channel").is_some());
    let before = rect(&h, "Move Properties group");
    h.run_steps(40);
    let tab = rect(&h, "Channels panel").center();
    double_click(&mut h, tab);
    assert!(layout(&h).right[0].groups[2].collapsed);
    assert!(h.query_by_label("New Alpha Channel").is_none());
    let after = rect(&h, "Move Properties group");
    assert!(after.top() > before.top(), "the others take the room");
    // One click opens it again, and so does a double click.
    h.run_steps(60);
    let tab = rect(&h, "Channels panel").center();
    double_click(&mut h, tab);
    assert!(!layout(&h).right[0].groups[2].collapsed);
}

#[test]
fn dragging_a_tab_onto_another_group_joins_it() {
    let mut h = with_document(100, 100);
    let from = rect(&h, "Swatches panel").center();
    let to = rect(&h, "Channels panel").center() - vec2(10.0, 0.0);
    drag_screen(&mut h, from, to);
    frames(&mut h);
    assert_eq!(
        tabs(&h, 0, 2),
        vec![P::Layers, P::Swatches, P::Channels, P::Paths]
    );
    assert!(layout(&h).is_front(P::Swatches));
}

#[test]
fn dragging_between_groups_makes_a_group_of_its_own() {
    let mut h = with_document(100, 100);
    let from = rect(&h, "Paths panel").center();
    let to = rect(&h, "Move Properties group").left_top() + vec2(120.0, -6.0);
    drag_screen(&mut h, from, to);
    frames(&mut h);
    assert_eq!(tabs(&h, 0, 1), vec![P::Paths]);
    assert_eq!(layout(&h).right[0].groups.len(), 4);
}

#[test]
fn a_group_floats_moves_and_docks_again() {
    let mut h = with_document(100, 100);
    let from = bare_bar(&h, "Layers menu");
    drag_screen(&mut h, from, pos2(500.0, 300.0));
    frames(&mut h);
    let layers = vec![P::Layers, P::Channels, P::Paths];
    assert_eq!(layout(&h).floats[0].group.tabs, layers);
    assert_eq!(layout(&h).right[0].groups.len(), 2);
    // The bar moves the window.
    let was = layout(&h).floats[0].pos;
    let bar = bare_bar(&h, "Layers menu");
    drag_screen(&mut h, bar, bar + vec2(-60.0, 80.0));
    frames(&mut h);
    let now = layout(&h).floats[0].pos;
    assert!((now[0] - was[0] + 60.0).abs() < 2.0 && (now[1] - was[1] - 80.0).abs() < 2.0);
    // The corner resizes it.
    let f = layout(&h).floats[0].clone();
    let corner = pos2(f.pos[0] + f.size[0] - 4.0, f.pos[1] + f.size[1] - 4.0);
    drag_screen(&mut h, corner, corner + vec2(50.0, 30.0));
    frames(&mut h);
    let size = layout(&h).floats[0].size;
    assert!((size[0] - f.size[0] - 50.0).abs() < 2.0 && (size[1] - f.size[1] - 30.0).abs() < 2.0);
    // Dropped on the left edge of the picture it makes a column there.
    let bar = bare_bar(&h, "Layers menu");
    let edge = h.state().workspace.geometry.canvas.left() + 10.0;
    drag_screen(&mut h, bar, pos2(edge, 400.0));
    frames(&mut h);
    assert!(layout(&h).floats.is_empty());
    assert_eq!(layout(&h).left[0].groups[0].tabs, layers);
}

#[test]
fn the_borders_between_groups_and_beside_a_column_move() {
    let mut h = with_document(100, 100);
    let strips = &h.state().workspace.geometry.strips;
    let whole = |group| {
        let spot = Spot::Dock {
            side: Side::Right,
            column: 0,
            group,
        };
        strips.iter().find(|s| s.spot == spot).unwrap().whole
    };
    let (properties, layers) = (whole(1), whole(2));
    let border = pos2(
        layers.center().x,
        (properties.bottom() + layers.top()) / 2.0,
    );
    drag_screen(&mut h, border, border - vec2(0.0, 90.0));
    frames(&mut h);
    let top = rect(&h, "Move Layers group").top();
    assert!((layers.top() - top - 90.0).abs() < 3.0, "Layers is taller");
    // The edge of the column.
    let was = layout(&h).right[0].width;
    let edge = pos2(layers.left() + 1.0, layers.center().y);
    drag_screen(&mut h, edge, edge - vec2(70.0, 0.0));
    frames(&mut h);
    assert!((layout(&h).right[0].width - was - 70.0).abs() < 3.0);
}

#[test]
fn the_layers_list_uses_the_height_it_is_given() {
    let mut h = with_document(100, 100);
    let height = |h: &App| rect(h, "Add Layer Mask").top() - rect(h, "Move Layers group").bottom();
    let before = height(&h);
    for id in [P::Colour, P::Properties] {
        h.state_mut().settings.layout.hide_group(id);
    }
    frames(&mut h);
    assert!(height(&h) > before + 200.0, "no fixed cap on the list");
}

#[test]
fn a_column_folds_to_icons_and_an_icon_opens_its_panel_beside_it() {
    let mut h = with_document(100, 100);
    let icon = rect(&h, "History panel").center();
    h.get_by_label("History panel").click();
    frames(&mut h);
    assert_eq!(h.state().workspace.flyout, Some(P::History));
    assert!(h.query_by_label("New").is_some(), "the panel is open");
    // A click on the picture closes it.
    let on_canvas = h.state().workspace.geometry.canvas.left_center() + vec2(40.0, 0.0);
    drag_screen(&mut h, on_canvas, on_canvas);
    frames(&mut h);
    assert_eq!(h.state().workspace.flyout, None);
    // So does a second click on the icon.
    for open in [true, false] {
        h.run_steps(40);
        drag_screen(&mut h, icon, icon);
        frames(&mut h);
        assert_eq!(h.state().workspace.flyout.is_some(), open);
    }
    // The double arrow opens the icon column out and folds the wide one.
    h.get_by_label("Expand Panels").click();
    frames(&mut h);
    assert!(!layout(&h).right[1].icons);
    let wide = h.get_all_by_label("Collapse to Icons");
    let last = wide.max_by(|a, b| a.rect().left().total_cmp(&b.rect().left()));
    last.unwrap().click();
    frames(&mut h);
    assert!(
        layout(&h).right[0].icons,
        "folded, with names beside the icons"
    );
    assert!(rect(&h, "Layers panel").width() > 100.0);
}

#[test]
fn a_flyout_stays_open_while_its_own_menu_is_used() {
    let mut h = with_document(100, 100);
    h.get_by_label("History panel").click();
    frames(&mut h);
    h.get_by_label("History menu").click();
    frames(&mut h);
    assert!(h.query_by_label("Close Tab Group").is_some());
    assert_eq!(h.state().workspace.flyout, Some(P::History));
    h.get_by_label("Close Tab Group").click();
    frames(&mut h);
    assert!(!layout(&h).is_shown(P::History));
}

#[test]
fn right_clicking_a_tab_minimizes_folds_and_closes() {
    let mut h = with_document(100, 100);
    let pick = |h: &mut App, name: &str| {
        h.get_by_label("Layers panel").click_secondary();
        frames(h);
        h.get_by_label(name).click();
        frames(h);
    };
    pick(&mut h, "Minimize");
    assert!(layout(&h).right[0].groups[2].collapsed);
    pick(&mut h, "Restore");
    assert!(layout(&h).is_front(P::Layers));
    pick(&mut h, "Close");
    assert!(!layout(&h).is_shown(P::Layers) && layout(&h).is_shown(P::Paths));
    h.state_mut().open_panel(P::Layers);
    frames(&mut h);
    assert_eq!(tabs(&h, 0, 2), vec![P::Layers, P::Channels, P::Paths]);
}

#[test]
fn escape_cancels_a_drag() {
    let mut h = with_document(100, 100);
    let was = layout(&h).clone();
    let from = rect(&h, "Swatches panel").center();
    h.input_mut().events.push(egui::Event::PointerMoved(from));
    h.step();
    common::button(&mut h, from, true);
    h.step();
    let to = pos2(500.0, 400.0);
    h.input_mut().events.push(egui::Event::PointerMoved(to));
    h.step();
    h.step();
    assert!(h.state().workspace.panel_drag.is_some());
    h.key_press(egui::Key::Escape);
    h.step();
    common::button(&mut h, to, false);
    frames(&mut h);
    assert_eq!(layout(&h), &was);
}
