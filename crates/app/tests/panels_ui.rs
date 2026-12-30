//! The Navigator, Info and Histogram panels.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, button, settle, with_document};
use egui::{Event, Pos2, pos2};
use egui_kittest::kittest::Queryable;
use photogon::workspace::layout::PanelId;

fn show_panel(h: &mut App, id: PanelId) {
    common::only_panel(h, id);
}

/// A pointer drag between two screen points, in small steps.
fn drag_screen(h: &mut App, a: Pos2, b: Pos2) {
    h.input_mut().events.push(Event::PointerMoved(a));
    h.step();
    button(h, a, true);
    h.step();
    for i in 1..=5 {
        let p = a + (b - a) * (i as f32 / 5.0);
        h.input_mut().events.push(Event::PointerMoved(p));
        h.step();
    }
    button(h, b, false);
    settle(h);
}

#[test]
fn the_new_panels_start_hidden_and_the_window_menu_brings_them_back() {
    let mut h = with_document(200, 200);
    for title in ["Navigator panel", "Histogram panel"] {
        assert!(h.query_by_label(title).is_none(), "{title} starts hidden");
    }
    h.get_by_label("Window").click();
    common::frames(&mut h);
    h.get_by_label("Navigator").click();
    common::frames(&mut h);
    assert!(h.state().settings.layout.is_shown(PanelId::Navigator));
    assert!(h.query_by_label("Navigator view").is_some());
    assert!(h.query_by_label("Navigator zoom").is_some());
    // It opened beside its icon, and a click elsewhere puts it away.
    h.get_by_label("Window").click();
    common::frames(&mut h);
    assert!(h.query_by_label("Navigator view").is_none());
}

#[test]
fn clicking_the_navigator_moves_the_view_there() {
    let mut h = with_document(2000, 1500);
    show_panel(&mut h, PanelId::Navigator);
    {
        let tab = h.state_mut().tab_mut().unwrap();
        tab.view.fit_pending = false;
        tab.view.zoom = 1.0;
    }
    common::frames(&mut h);
    let thumb = h.get_by_label("Navigator view").rect();
    let at = pos2(
        thumb.left() + thumb.width() * 0.25,
        thumb.top() + thumb.height() * 0.25,
    );
    drag_screen(&mut h, at, at + egui::vec2(0.5, 0.5));
    let centre = h.state().tab().unwrap().view.center;
    assert!(
        (centre.x - 500.0).abs() < 60.0 && (centre.y - 375.0).abs() < 60.0,
        "the view center is {centre:?}"
    );
}

#[test]
fn the_navigator_zoom_box_changes_the_zoom() {
    let mut h = with_document(400, 300);
    show_panel(&mut h, PanelId::Navigator);
    h.state_mut().tab_mut().unwrap().view.fit_pending = false;
    h.state_mut().tab_mut().unwrap().view.zoom = 1.0;
    common::frames(&mut h);
    let before = h.state().tab().unwrap().view.zoom;
    // The slider answers to the keyboard, like the status bar's does.
    h.get_by_label("Navigator zoom").focus();
    h.key_press(egui::Key::ArrowRight);
    common::frames(&mut h);
    assert!(h.state().tab().unwrap().view.zoom > before);
}

#[test]
fn the_histogram_counts_the_picture_and_shows_the_figures() {
    let mut h = with_document(200, 200);
    show_panel(&mut h, PanelId::Histogram);
    for _ in 0..400 {
        h.step();
        if h.query_by_label("40000").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        h.query_by_label("40000").is_some(),
        "200 x 200 pixels counted"
    );
    assert!(
        h.query_by_label("255.00").is_some(),
        "a white picture has mean 255"
    );
    assert!(h.query_by_label("Histogram graph").is_some());
    assert!(
        h.query_by_role_and_label(egui::Role::ComboBox, "Channel")
            .is_some()
    );
    assert!(
        h.query_by_role_and_label(egui::Role::ComboBox, "Source")
            .is_some()
    );
}

#[test]
fn the_histogram_counts_again_after_an_edit() {
    let mut h = with_document(100, 100);
    show_panel(&mut h, PanelId::Histogram);
    for _ in 0..400 {
        h.step();
        if h.query_by_label("255.00").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.state_mut().tab_mut().unwrap().edit("Black", |doc| {
        let rect = doc.canvas();
        if let Some(layer) = doc.active_layer_mut() {
            layer.write_canvas8(rect, &vec![[0, 0, 0, 255]; rect.area()]);
        }
    });
    for _ in 0..400 {
        h.step();
        if h.query_by_label("0.00").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        h.query_by_label("0.00").is_some(),
        "the mean follows the edit"
    );
}

#[test]
fn the_info_panel_reads_the_colour_under_the_pointer() {
    let mut h = with_document(200, 200);
    show_panel(&mut h, PanelId::Info);
    let on = common::screen(&h, 30.0, 40.0);
    h.input_mut().events.push(Event::PointerMoved(on));
    common::frames(&mut h);
    common::frames(&mut h);
    assert!(
        h.query_by_label("R 255  G 255  B 255   #FFFFFF").is_some(),
        "the color of a white picture is read"
    );
    assert!(h.query_by_label("30, 40 px").is_some());
    assert!(h.query_by_label("200 x 200 px  72 dpi").is_some());
}
