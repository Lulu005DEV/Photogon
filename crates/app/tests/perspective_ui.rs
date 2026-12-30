//! The Perspective Crop tool in the app.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, settle, with_document};
use egui::Key;
use photogon::tools::Tool;
use photogon_core::{Layer, LayerKind};

fn document() -> App {
    let mut h = with_document(200, 160);
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.allocate_id();
    tab.doc.insert_top(Layer::new(id, "Top", LayerKind::Raster));
    settle(&mut h);
    choose(&mut h, Tool::PerspectiveCrop);
    h
}

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

fn size(h: &App) -> (u32, u32) {
    let doc = &h.state().tab().unwrap().doc;
    (doc.width, doc.height)
}

fn finish(h: &mut App) {
    settle(h);
    for _ in 0..20 {
        h.step();
    }
}

#[test]
fn the_tool_is_built() {
    assert!(Tool::PerspectiveCrop.available());
}

#[test]
fn a_dragged_rectangle_gets_four_corners_that_can_be_pulled_apart() {
    let mut h = document();
    drag(&mut h, (40.0, 30.0), (140.0, 110.0));
    let c = h.state().tools.corners.unwrap();
    assert_eq!(
        (c.at[0].x, c.at[0].y, c.at[2].x, c.at[2].y),
        (40.0, 30.0, 140.0, 110.0)
    );
    // Pull the bottom right corner outwards: the shape is no rectangle now.
    drag(&mut h, (140.0, 110.0), (170.0, 130.0));
    let c = h.state().tools.corners.unwrap();
    assert_eq!((c.at[2].x, c.at[2].y), (170.0, 130.0));
    assert_eq!((c.at[0].x, c.at[0].y), (40.0, 30.0));
    assert_eq!((c.at[1].x, c.at[1].y), (140.0, 30.0), "the others stay");
}

#[test]
fn enter_straightens_every_layer_and_is_one_undo_step() {
    let mut h = document();
    drag(&mut h, (40.0, 30.0), (140.0, 110.0));
    drag(&mut h, (140.0, 110.0), (170.0, 130.0));
    let before = steps(&h);
    h.key_press(Key::Enter);
    finish(&mut h);
    // Top edge 100 long, bottom edge 131.5; left edge 80, right edge 104.4.
    assert_eq!(size(&h), (116, 92));
    // Since 0.3.3 the layers stay apart.
    assert_eq!(h.state().tab().unwrap().doc.root().len(), 2);
    assert_eq!(steps(&h), before + 1);
    h.state_mut().tab_mut().unwrap().undo();
    assert_eq!(size(&h), (200, 160));
    assert_eq!(h.state().tab().unwrap().doc.root().len(), 2);
}

#[test]
fn escape_drops_the_corners_and_changes_nothing() {
    let mut h = document();
    drag(&mut h, (40.0, 30.0), (140.0, 110.0));
    let before = steps(&h);
    h.key_press(Key::Escape);
    finish(&mut h);
    assert!(h.state().tools.corners.is_none());
    assert_eq!(steps(&h), before);
    assert_eq!(size(&h), (200, 160));
}

#[test]
fn dragging_inside_moves_the_whole_shape() {
    let mut h = document();
    drag(&mut h, (40.0, 30.0), (140.0, 110.0));
    drag(&mut h, (90.0, 70.0), (100.0, 80.0));
    let c = h.state().tools.corners.unwrap();
    assert_eq!((c.at[0].x, c.at[0].y), (50.0, 40.0));
    assert_eq!((c.at[2].x, c.at[2].y), (150.0, 120.0));
}
