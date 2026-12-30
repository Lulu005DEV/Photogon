//! 0.3 Phase 18: the Vanishing Point window.

#![allow(clippy::unwrap_used)]

mod common;

use common::mouse::{click_with, drag_with};
use common::{App, harness, pixel, run, settle};
use egui::{Event, Key, Modifiers, pos2};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::stage::Stage;
use photogon::stage::plane::{Kit, Work};
use photogon_core::{Document, IRect};

const GRAY: [u8; 4] = [150, 150, 150, 255];
const RED: [u8; 4] = [220, 30, 30, 255];

/// Gray, with a red square in the left half of the plane that is clicked.
fn wall() -> App {
    let mut h = harness();
    let mut doc = Document::new(600, 400, Some(GRAY));
    let layer = doc.active_layer_mut().unwrap();
    layer.write_canvas8(IRect::new(140, 170, 60, 60), &[RED; 3600]);
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    run(&mut h, Command::VanishingPoint);
    settle(&mut h);
    h
}

fn window(h: &mut App) -> &mut Work {
    match h.state_mut().stage.as_mut().unwrap() {
        Stage::Plane(w) => w,
        _ => panic!("another window"),
    }
}

fn click(h: &mut App, x: f32, y: f32, held: Modifiers) {
    let at = window(h).easel.view.to_screen(pos2(x, y));
    click_with(h, at, held);
    settle(h);
}

fn drag(h: &mut App, a: (f32, f32), b: (f32, f32), held: Modifiers) {
    let view = window(h).easel.view;
    let on = |p: (f32, f32)| view.to_screen(pos2(p.0, p.1));
    drag_with(h, on(a), on(b), held);
    settle(h);
}

/// Four clicks: a plane that is as seen from the front, 400 by 200.
fn plane(h: &mut App) {
    for (x, y) in [
        (100.0, 100.0),
        (500.0, 100.0),
        (500.0, 300.0),
        (100.0, 300.0),
    ] {
        click(h, x, y, Modifiers::NONE);
    }
    assert_eq!(window(h).planes.len(), 1);
    assert_eq!(window(h).kit, Kit::Edit);
}

fn ok(h: &mut App) {
    h.get_by_label("OK").click();
    settle(h);
    assert!(h.state().stage.is_none());
}

#[test]
fn four_clicks_make_a_plane_that_stays_with_the_document() {
    let mut h = wall();
    plane(&mut h);
    drag(&mut h, (100.0, 100.0), (120.0, 110.0), Modifiers::NONE);
    let c = window(&mut h).planes[0].corners[0];
    assert!(
        (c.0 - 120.0).abs() < 1.5 && (c.1 - 110.0).abs() < 1.5,
        "{c:?}"
    );
    // Ctrl folds another plane off the right side.
    drag(&mut h, (500.0, 200.0), (560.0, 200.0), Modifiers::COMMAND);
    assert_eq!(window(&mut h).planes[0].wings.len(), 1);
    h.key_press(Key::Delete);
    settle(&mut h);
    assert!(window(&mut h).planes[0].wings.is_empty());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(window(&mut h).planes[0].wings.len(), 1);
    let kept = window(&mut h).planes.clone();
    ok(&mut h);
    assert_eq!(h.state().tab().unwrap().doc.extras.planes, kept);
    assert_eq!(pixel(&h, 300, 200), GRAY, "the picture is as it was");
    run(&mut h, Command::VanishingPoint);
    settle(&mut h);
    assert_eq!(window(&mut h).planes, kept, "and they are there again");
}

#[test]
fn the_stamp_and_the_brush_paint_on_the_plane() {
    let mut h = wall();
    plane(&mut h);
    h.key_press(Key::S);
    settle(&mut h);
    window(&mut h).brush.size = 90.0;
    window(&mut h).brush.hardness = 100.0;
    click(&mut h, 170.0, 200.0, Modifiers::ALT);
    click(&mut h, 400.0, 200.0, Modifiers::NONE);
    assert_eq!(pixel(&h, 400, 200), RED, "seen at once");
    assert_eq!(pixel(&h, 435, 200), GRAY, "the square is no larger");
    h.key_press(Key::B);
    settle(&mut h);
    window(&mut h).brush.color = [0, 0, 255, 255];
    window(&mut h).brush.size = 20.0;
    drag(&mut h, (300.0, 280.0), (300.0, 350.0), Modifiers::NONE);
    assert_eq!(pixel(&h, 300, 290), [0, 0, 255, 255]);
    assert_eq!(pixel(&h, 300, 330), GRAY, "not beyond the plane");
    ok(&mut h);
    assert_eq!(pixel(&h, 400, 200), RED);
    run(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 400, 200), GRAY);
    assert_eq!(pixel(&h, 300, 290), GRAY, "all of it was one step");
}

#[test]
fn an_area_is_copied_and_a_pasted_picture_slides_over_the_plane() {
    let mut h = wall();
    plane(&mut h);
    h.key_press(Key::M);
    settle(&mut h);
    window(&mut h).marquee.feather = 0.0;
    drag(&mut h, (130.0, 160.0), (210.0, 240.0), Modifiers::NONE);
    assert!(window(&mut h).marquee.area.is_some());
    drag(&mut h, (170.0, 200.0), (370.0, 200.0), Modifiers::ALT);
    assert!(window(&mut h).marquee.float.is_some());
    click(&mut h, 480.0, 120.0, Modifiers::NONE);
    assert!(
        window(&mut h).marquee.float.is_none(),
        "a click beside it lays it down"
    );
    assert_eq!((pixel(&h, 370, 200), pixel(&h, 170, 200)), (RED, RED));
    let blue = egui::ColorImage::filled([100, 50], egui::Color32::from_rgb(0, 0, 255));
    h.event(Event::PasteImage(blue.into()));
    settle(&mut h);
    assert_eq!(window(&mut h).kit, Kit::Transform);
    drag(&mut h, (300.0, 200.0), (430.0, 270.0), Modifiers::NONE);
    ok(&mut h);
    assert_eq!(pixel(&h, 430, 270), [0, 0, 255, 255]);
    assert_eq!(pixel(&h, 300, 200), GRAY);
}

#[test]
fn escape_puts_everything_back() {
    let mut h = wall();
    plane(&mut h);
    h.key_press(Key::B);
    settle(&mut h);
    drag(&mut h, (300.0, 200.0), (320.0, 200.0), Modifiers::NONE);
    assert_ne!(pixel(&h, 310, 200), GRAY);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().stage.is_none());
    assert_eq!(pixel(&h, 310, 200), GRAY);
    let tab = h.state().tab().unwrap();
    assert!(tab.doc.extras.planes.is_empty() && !tab.history.can_undo());
}
