//! 0.3 Phase 18: the Content-Aware Fill window.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, drag_screen, harness, pixel, run, settle};
use egui::{Key, pos2};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::stage::Stage;
use photogon::stage::refill::{Area, Work};
use photogon_core::paint::{Adapt, FillTo};
use photogon_core::select::{self, SelectOp};
use photogon_core::{Document, IRect};

const GREEN: [u8; 4] = [40, 150, 60, 255];
const SAND: [u8; 4] = [210, 180, 120, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// Green at the left, sand at the right, and a black thing in the middle that
/// is selected.
fn meadow() -> App {
    let mut h = harness();
    let mut doc = Document::new(300, 200, Some(GREEN));
    let layer = doc.active_layer_mut().unwrap();
    layer.write_canvas8(IRect::new(150, 0, 150, 200), &[SAND; 30000]);
    layer.write_canvas8(IRect::new(135, 85, 30, 30), &[BLACK; 900]);
    let shape = select::rectangle(IRect::new(130, 80, 40, 40), doc.canvas());
    select::apply(&mut doc, shape, SelectOp::Replace, 0.0);
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    run(&mut h, Command::ContentAwareFill);
    settle(&mut h);
    h
}

fn window(h: &mut App) -> &mut Work {
    match h.state_mut().stage.as_mut().unwrap() {
        Stage::Refill(w) => w,
        _ => panic!("another window"),
    }
}

fn near(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 12)
}

#[test]
fn it_fills_onto_a_new_layer_in_one_step() {
    let mut h = meadow();
    assert!(window(&mut h).result.is_some(), "the preview is there");
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().stage.is_none());
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.rows().len(), 2);
    assert!(doc.selection.is_some());
    assert_ne!(pixel(&h, 150, 100), BLACK);
    run(&mut h, Command::Undo);
    assert_eq!(h.state().tab().unwrap().doc.rows().len(), 1);
    assert_eq!(pixel(&h, 150, 100), BLACK);
}

#[test]
fn only_the_painted_area_is_copied_from() {
    let mut h = meadow();
    h.get_by_label("Custom").click();
    settle(&mut h);
    let w = window(&mut h);
    assert_eq!(w.area, Area::Custom);
    assert!(w.result.is_none(), "nothing is painted yet");
    w.size = 80.0;
    w.to = FillTo::Layer;
    w.how.color = Adapt::None;
    let view = w.easel.view;
    let on = |x: f32, y: f32| view.to_screen(pos2(x, y));
    drag_screen(&mut h, on(230.0, 60.0), on(250.0, 150.0));
    settle(&mut h);
    assert!(window(&mut h).result.is_some());
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(h.state().tab().unwrap().doc.rows().len(), 1);
    assert!(near(pixel(&h, 160, 100), SAND), "{:?}", pixel(&h, 160, 100));
}

#[test]
fn apply_goes_on_and_escape_keeps_what_was_applied() {
    let mut h = meadow();
    h.get_by_label("Apply").click();
    settle(&mut h);
    assert!(h.state().stage.is_some());
    assert!(!window(&mut h).sample.content_bounds().is_empty());
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().stage.is_none());
    assert_eq!(h.state().tab().unwrap().doc.rows().len(), 2);
    assert_ne!(pixel(&h, 150, 100), BLACK);
}
