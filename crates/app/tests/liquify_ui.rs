//! 0.3 Phase 18: the Liquify window.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, drag_screen, harness, run, settle};
use egui::{Key, Modifiers, pos2};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::stage::Stage;
use photogon::stage::liquify::{Kit, Work};
use photogon_core::filter::liquify::Tool;
use photogon_core::select::{self, SelectOp};
use photogon_core::{Document, IRect};

/// Black with a white stripe at x 145 to 154.
fn striped() -> App {
    let mut h = harness();
    let mut doc = Document::new(300, 200, Some([0, 0, 0, 255]));
    let layer = doc.active_layer_mut().unwrap();
    layer.write_canvas8(IRect::new(145, 0, 10, 200), &[[255; 4]; 2000]);
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    h
}

fn enter(h: &mut App) {
    run(h, Command::Liquify);
    settle(h);
    assert!(h.state().stage.is_some());
}

fn window(h: &mut App) -> &mut Work {
    match h.state_mut().stage.as_mut().unwrap() {
        Stage::Liquify(w) => w,
        #[allow(unreachable_patterns)]
        _ => panic!("another window"),
    }
}

fn drag(h: &mut App, a: (f32, f32), b: (f32, f32)) {
    let view = window(h).easel.view;
    let on = |p: (f32, f32)| view.to_screen(pos2(p.0, p.1));
    drag_screen(h, on(a), on(b));
}

fn level(h: &App, x: i32, y: i32) -> u8 {
    common::pixel(h, x, y)[0]
}

#[test]
fn strokes_undo_one_by_one_and_ok_is_one_step() {
    let mut h = striped();
    enter(&mut h);
    window(&mut h).size = 80.0;
    drag(&mut h, (150.0, 100.0), (180.0, 100.0));
    let once = window(&mut h).mesh.clone();
    drag(&mut h, (150.0, 40.0), (180.0, 40.0));
    assert_ne!(window(&mut h).mesh, once);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(window(&mut h).mesh, once);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().stage.is_none());
    assert!(level(&h, 150, 100) < 100 && level(&h, 150, 40) == 255);
    run(&mut h, Command::Undo);
    assert_eq!(level(&h, 150, 100), 255);
}

#[test]
fn what_is_not_selected_is_frozen_and_keys_choose_the_tools() {
    let mut h = striped();
    let tab = h.state_mut().tab_mut().unwrap();
    let shape = select::rectangle(IRect::new(0, 0, 300, 100), tab.doc.canvas());
    select::apply(&mut tab.doc, shape, SelectOp::Replace, 0.0);
    enter(&mut h);
    let w = window(&mut h);
    assert_eq!(
        (w.mesh.held(150.0, 50.0), w.mesh.held(150.0, 150.0)),
        (0.0, 1.0)
    );
    for (key, tool) in [
        (Key::B, Tool::Bloat),
        (Key::C, Tool::TwirlClockwise),
        (Key::D, Tool::Thaw),
    ] {
        h.key_press(key);
        settle(&mut h);
        assert_eq!(window(&mut h).kit, Kit::Tool(tool));
    }
    window(&mut h).size = 60.0;
    drag(&mut h, (140.0, 150.0), (160.0, 150.0));
    assert_eq!(window(&mut h).mesh.held(150.0, 150.0), 0.0, "thawed");
    h.get_by_label("Mask All").click();
    settle(&mut h);
    assert_eq!(window(&mut h).mesh.held(20.0, 20.0), 1.0);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().stage.is_none());
    assert_eq!(level(&h, 150, 50), 255);
}

#[test]
fn a_smart_object_keeps_the_strokes() {
    let mut h = striped();
    run(&mut h, Command::ConvertToSmart);
    settle(&mut h);
    enter(&mut h);
    window(&mut h).size = 80.0;
    drag(&mut h, (150.0, 100.0), (180.0, 100.0));
    let mesh = window(&mut h).mesh.clone();
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(level(&h, 150, 100) < 100);
    let id = h.state().tab().unwrap().doc.active.unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().edit_smart_filter(&ctx, id, 0);
    settle(&mut h);
    assert_eq!(window(&mut h).mesh, mesh, "the strokes are there again");
    h.get_by_label("Restore All").click();
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(level(&h, 150, 100), 255);
}
