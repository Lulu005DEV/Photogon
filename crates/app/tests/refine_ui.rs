//! 0.3 Phase 6: the Select and Mask workspace.

#![allow(clippy::unwrap_used)]

mod common;

use common::mouse::{hold_drag, let_go};
use common::refine::{RED, at, boxed, enter, ok, select_box};
use common::{App, drag, frames, run, screen, settle, steps, with_document};
use egui::{Key, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::refining::Brushing;
use photogon_core::{IRect, select};

#[test]
fn it_takes_the_window_and_gives_it_back() {
    let mut h = boxed();
    select_box(&mut h, (200.0, 100.0), (440.0, 320.0));
    let before = steps(&h);
    // Ctrl+Alt+R.
    let held = Modifiers {
        alt: true,
        ctrl: true,
        command: true,
        ..Modifiers::NONE
    };
    h.key_press_modifiers(held, Key::R);
    settle(&mut h);
    settle(&mut h);
    assert!(h.state().refining.is_some());
    assert!(h.query_by_label("Layers").is_none(), "no panels");
    assert!(h.query_by_label("Refine Edge Brush (R)").is_some());
    assert!(h.query_by_label("Canvas").is_some());
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().refining.is_none());
    assert_eq!(steps(&h), before, "Cancel changes nothing");
    assert_eq!(at(&h, 300, 200), 255);
}

#[test]
fn without_a_change_the_selection_comes_back_as_it_was() {
    let mut h = boxed();
    select_box(&mut h, (210.0, 110.0), (430.0, 300.0));
    enter(&mut h);
    ok(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(select::bounds(doc), Some(IRect::new(210, 110, 220, 190)));
    assert_eq!(at(&h, 210, 110), 255);
}

#[test]
fn the_brush_adds_alt_takes_away_and_ctrl_z_goes_back() {
    let mut h = boxed();
    enter(&mut h);
    let s = h.state_mut().refining.as_mut().unwrap();
    s.tool = Brushing::Brush;
    s.size = 40.0;
    drag(&mut h, (100.0, 200.0), (300.0, 200.0));
    let base = |h: &App, x: usize, y: usize| {
        let s = h.state().refining.as_ref().unwrap();
        s.now.base[y * 640 + x]
    };
    assert_eq!((base(&h, 200, 200), base(&h, 200, 250)), (255, 0));
    let (a, b) = (screen(&h, 200.0, 200.0), screen(&h, 210.0, 200.0));
    hold_drag(&mut h, a, b, PointerButton::Primary, Modifiers::ALT);
    let_go(&mut h, b, PointerButton::Primary);
    assert_eq!((base(&h, 205, 200), base(&h, 120, 200)), (0, 255));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(base(&h, 205, 200), 255);
    ok(&mut h);
    assert_eq!((at(&h, 205, 200), at(&h, 205, 260)), (255, 0));
}

#[test]
fn quick_and_object_selection_find_the_box() {
    let mut h = boxed();
    enter(&mut h);
    drag(&mut h, (260.0, 200.0), (340.0, 220.0));
    ok(&mut h);
    assert_eq!((at(&h, 210, 110), at(&h, 430, 310)), (255, 255));
    assert_eq!(at(&h, 150, 200), 0);
    run(&mut h, Command::Deselect);
    enter(&mut h);
    h.get_by_label("Object Selection Tool (O)").click();
    frames(&mut h);
    drag(&mut h, (170.0, 80.0), (470.0, 350.0));
    ok(&mut h);
    assert!(at(&h, 300, 200) > 200, "{}", at(&h, 300, 200));
    assert!(at(&h, 180, 90) < 60, "{}", at(&h, 180, 90));
}

#[test]
fn the_lasso_and_invert_work_on_the_same_selection() {
    let mut h = boxed();
    enter(&mut h);
    h.key_press(Key::L);
    frames(&mut h);
    let loop_ = [
        (100.0, 100.0),
        (300.0, 100.0),
        (300.0, 300.0),
        (100.0, 300.0),
        (100.0, 100.0),
    ];
    common::trace(&mut h, &loop_);
    h.get_by_label("Invert").click();
    settle(&mut h);
    ok(&mut h);
    assert_eq!((at(&h, 200, 200), at(&h, 400, 200)), (0, 255));
}

#[test]
fn the_other_layers_step_aside_and_come_back() {
    let mut h = with_document(640, 420);
    run(&mut h, Command::NewLayer);
    let tab = h.state_mut().tab_mut().unwrap();
    let area = IRect::new(100, 100, 200, 200);
    let layer = tab.doc.active_layer_mut().unwrap();
    layer.write_canvas8(area, &vec![RED; area.area()]);
    enter(&mut h);
    settle(&mut h);
    let shown = |h: &App| {
        let doc = &h.state().tab().unwrap().doc;
        doc.layers().filter(|l| l.props.visible).count()
    };
    assert_eq!(shown(&h), 1);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(shown(&h), 2);
}
