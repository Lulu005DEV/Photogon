//! 0.2 Phase 1: Ctrl+click thumbnail, Alt for the eyedropper, drag to zoom.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, settle, with_document};
use egui::{Event, Modifiers, Role};
use egui_kittest::kittest::Queryable;
use photogon::tools::Tool;
use photogon_core::select;
use photogon_core::{IRect, Layer};

const BLACK: [u8; 4] = [0, 0, 0, 255];

fn square_layer(h: &mut App, name: &str, rect: IRect, colour: [u8; 4]) {
    let tab = h.state_mut().tab_mut().unwrap();
    let mut layer = Layer::raster(tab.doc.allocate_id(), name);
    layer.write_canvas8(rect, &vec![colour; rect.area()]);
    tab.doc.insert_above_active(layer);
    h.step();
}

#[test]
fn ctrl_click_on_a_thumbnail_loads_that_layers_pixels_as_a_selection() {
    let mut h = with_document(200, 120);
    let rect = IRect::new(30, 20, 50, 40);
    square_layer(&mut h, "Badge", rect, [200, 0, 0, 255]);
    assert!(h.state().tab().unwrap().doc.selection.is_none());
    h.get_by_role_and_label(Role::Button, "Edit pixels of Badge")
        .click_modifiers(Modifiers::COMMAND);
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(select::bounds(doc), Some(rect));
}

#[test]
fn alt_with_the_brush_picks_a_colour_instead_of_painting() {
    let mut h = with_document(200, 120);
    square_layer(&mut h, "Black", IRect::new(20, 20, 40, 40), BLACK);
    h.state_mut().foreground = [255; 4];
    choose(&mut h, Tool::Brush);
    let steps = h.state().tab().unwrap().history.applied();
    h.event(Event::ModifiersChanged(Modifiers::ALT));
    h.step();
    drag(&mut h, (40.0, 40.0), (40.0, 40.0));
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.step();
    assert_eq!(h.state().foreground, BLACK);
    assert_eq!(
        h.state().tab().unwrap().history.applied(),
        steps,
        "nothing was painted"
    );
}

#[test]
fn dragging_with_the_zoom_tool_zooms_in_and_out_smoothly() {
    let mut h = with_document(400, 300);
    choose(&mut h, Tool::Zoom);
    let start = h.state().tab().unwrap().view.zoom;
    drag(&mut h, (200.0, 150.0), (260.0, 150.0));
    let in_zoom = h.state().tab().unwrap().view.zoom;
    assert!(in_zoom > start * 1.05, "{start} -> {in_zoom}");
    drag(&mut h, (200.0, 150.0), (140.0, 150.0));
    assert!(
        h.state().tab().unwrap().view.zoom < in_zoom,
        "dragging back zooms out"
    );
}

#[test]
fn the_status_bar_counts_layers_in_the_singular_and_plural() {
    let mut h = with_document(200, 120);
    assert!(h.query_by_label("1 layer").is_some());
    square_layer(&mut h, "Badge", IRect::new(0, 0, 10, 10), BLACK);
    settle(&mut h);
    assert!(h.query_by_label("2 layers").is_some());
    assert!(h.query_by_label("1 layer").is_none());
}
