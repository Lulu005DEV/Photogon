//! Patch and Content-Aware Move in the app: outline, then drag.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, button, choose, drag, pixel, screen, settle, with_document};
use photogon::tools::Tool;
use photogon_core::paint::PatchMode;
use photogon_core::tile::Plane;

const GREY: [u8; 4] = [150, 150, 150, 255];
const RED: [u8; 4] = [230, 30, 30, 255];

/// Grey with a red square at 14..26 x 18..30, which is selected.
fn square() -> App {
    let mut h = with_document(100, 50);
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    let mut area = Plane::new(0u8);
    let layer = tab.doc.layer_mut(id).unwrap();
    for y in 0..50 {
        for x in 0..100 {
            let inside = (14..26).contains(&x) && (18..30).contains(&y);
            layer.pixels.set8(x, y, if inside { RED } else { GREY });
            if inside {
                area.set(x, y, 255);
            }
        }
    }
    tab.doc.selection = Some(area);
    settle(&mut h);
    h
}

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

fn finish(h: &mut App) {
    settle(h);
    for _ in 0..20 {
        h.step();
    }
}

fn near(a: [u8; 4], b: [u8; 4]) -> bool {
    (0..3).all(|k| (i32::from(a[k]) - i32::from(b[k])).abs() <= 14)
}

#[test]
fn both_tools_are_built_and_the_move_says_basic() {
    assert!(Tool::Patch.available() && Tool::ContentMove.available());
    assert!(Tool::ContentMove.label().contains("basic"));
}

#[test]
fn destination_patch_copies_the_content_in_one_undoable_step() {
    let mut h = square();
    h.state_mut().tools.options.carry.mode = PatchMode::Destination;
    let before = steps(&h);
    choose(&mut h, Tool::Patch);
    drag(&mut h, (20.0, 24.0), (70.0, 24.0));
    finish(&mut h);
    assert!(near(pixel(&h, 69, 24), RED), "{:?}", pixel(&h, 69, 24));
    assert_eq!(pixel(&h, 19, 24), RED, "the original stays");
    assert_eq!(steps(&h), before + 1);
    // The selection followed the content to its new place.
    let selection = h.state().tab().unwrap().doc.selection.clone().unwrap();
    assert!(selection.get(69, 24) > 200 && selection.get(19, 24) == 0);
    h.state_mut().tab_mut().unwrap().undo();
    let tab = h.state().tab().unwrap();
    assert_eq!(tab.doc.active_layer().unwrap().pixels.get8(69, 24), GREY);
    assert!(tab.doc.selection.as_ref().unwrap().get(19, 24) > 200);
}

#[test]
fn source_patch_mends_the_area_and_keeps_the_selection_in_place() {
    let mut h = square();
    choose(&mut h, Tool::Patch);
    drag(&mut h, (20.0, 24.0), (60.0, 24.0));
    finish(&mut h);
    assert!(near(pixel(&h, 19, 24), GREY), "{:?}", pixel(&h, 19, 24));
    let selection = h.state().tab().unwrap().doc.selection.clone().unwrap();
    assert!(selection.get(19, 24) > 200);
}

#[test]
fn content_move_moves_the_object_and_fills_the_gap() {
    let mut h = square();
    choose(&mut h, Tool::ContentMove);
    drag(&mut h, (20.0, 24.0), (70.0, 24.0));
    finish(&mut h);
    assert!(near(pixel(&h, 69, 24), RED), "{:?}", pixel(&h, 69, 24));
    assert!(near(pixel(&h, 19, 24), GREY), "{:?}", pixel(&h, 19, 24));
}

#[test]
fn a_press_outside_the_selection_draws_a_lasso_instead() {
    let mut h = square();
    choose(&mut h, Tool::Patch);
    drag(&mut h, (60.0, 10.0), (80.0, 10.0));
    finish(&mut h);
    // A line is not an area, so the lasso ends by dropping the old selection.
    assert_eq!(pixel(&h, 19, 24), RED, "no pixels were touched");
    assert!(h.state().tab().unwrap().doc.selection.is_none());
}

#[test]
fn a_click_inside_the_selection_changes_nothing() {
    let mut h = square();
    choose(&mut h, Tool::ContentMove);
    let before = steps(&h);
    drag(&mut h, (20.0, 24.0), (20.0, 24.0));
    finish(&mut h);
    assert_eq!(steps(&h), before);
    assert_eq!(pixel(&h, 19, 24), RED);
}

/// Which pixels are shown while the drag from 20, 24 to 60, 24 goes on.
fn shown(tool: Tool, mode: PatchMode) -> Option<(i32, i32)> {
    let mut h = square();
    h.state_mut().tools.options.carry.mode = mode;
    choose(&mut h, tool);
    let (a, b) = (screen(&h, 20.0, 24.0), screen(&h, 60.0, 24.0));
    let events = |p| egui::Event::PointerMoved(p);
    h.input_mut().events.push(events(a));
    h.step();
    button(&mut h, a, true);
    h.step();
    for t in [0.5, 1.0] {
        h.input_mut().events.push(events(a + (b - a) * t));
        h.step();
    }
    let now = h.state().tools.carrying.as_ref().unwrap().shown.from();
    button(&mut h, b, false);
    finish(&mut h);
    assert!(h.state().tools.carrying.is_none());
    now
}

#[test]
fn the_picture_is_seen_while_it_is_dragged() {
    // The area takes on what lies where it is dragged to.
    assert_eq!(shown(Tool::Patch, PatchMode::Source), Some((40, 0)));
    // The content itself moves along.
    assert_eq!(shown(Tool::Patch, PatchMode::Destination), Some((0, 0)));
    assert_eq!(shown(Tool::ContentMove, PatchMode::Source), Some((0, 0)));
}
