//! The Clone Source panel and scaled, turned and mirrored copies.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, button, choose, drag, pixel, screen, settle, with_document};
use egui::{Event, Modifiers};
use photogon::tools::Tool;
use photogon_core::tile::Plane;

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

fn click(h: &mut App, at: (f32, f32), modifiers: Modifiers) {
    let p = screen(h, at.0, at.1);
    h.event(Event::ModifiersChanged(modifiers));
    h.input_mut().events.push(Event::PointerMoved(p));
    h.step();
    button(h, p, true);
    h.step();
    button(h, p, false);
    settle(h);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.step();
}

/// White, with a black vertical bar 10 wide and 40 tall centred at (40, 40).
fn bar() -> App {
    let mut h = with_document(200, 200);
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    let layer = tab.doc.layer_mut(id).unwrap();
    for y in 20..60 {
        for x in 35..45 {
            layer.pixels.set8(x, y, BLACK);
        }
    }
    settle(&mut h);
    choose(&mut h, Tool::Stamp);
    h.state_mut().tools.options.stamp.size = 60.0;
    h.state_mut().tools.options.stamp.hardness = 1.0;
    h
}

/// Alt-clicks the source and stamps once at (140, 140).
fn stamp(h: &mut App) {
    click(h, (40.0, 40.0), Modifiers::ALT);
    click(h, (140.0, 140.0), Modifiers::NONE);
}

#[test]
fn nothing_is_set_at_first_and_the_overlay_is_off() {
    let h = with_document(50, 50);
    let sources = &h.state().tools.sources;
    assert!(sources.slots.iter().all(Option::is_none));
    assert!(!sources.overlay);
}

#[test]
fn each_slot_keeps_its_own_point_and_transform() {
    let mut h = bar();
    click(&mut h, (20.0, 20.0), Modifiers::ALT);
    h.state_mut().tools.sources.slots[0].as_mut().unwrap().angle = 30.0;
    h.state_mut().tools.sources.active = 1;
    click(&mut h, (40.0, 40.0), Modifiers::ALT);
    let sources = &h.state().tools.sources;
    assert_eq!(sources.slots[0].unwrap().at, (20.0, 20.0));
    assert_eq!(sources.slots[0].unwrap().angle, 30.0);
    assert_eq!(sources.slots[1].unwrap().at, (40.0, 40.0));
    assert!(sources.slots[1].unwrap().is_plain());
    // Setting the point again moves it but keeps how it was changed.
    h.state_mut().tools.sources.active = 0;
    click(&mut h, (25.0, 25.0), Modifiers::ALT);
    let again = h.state().tools.sources.slots[0].unwrap();
    assert_eq!((again.at, again.angle), ((25.0, 25.0), 30.0));
}

#[test]
fn a_plain_copy_is_the_same_bar() {
    let mut h = bar();
    stamp(&mut h);
    assert_eq!(pixel(&h, 140, 150), BLACK);
    assert_eq!(pixel(&h, 148, 140), WHITE);
}

#[test]
fn a_copy_at_twice_the_size_is_a_wider_bar() {
    let mut h = bar();
    click(&mut h, (40.0, 40.0), Modifiers::ALT);
    h.state_mut().tools.sources.slots[0].as_mut().unwrap().scale = 200.0;
    click(&mut h, (140.0, 140.0), Modifiers::NONE);
    // Eight pixels from the middle was white, now it is inside the bar.
    assert_eq!(pixel(&h, 148, 140), BLACK);
    assert_eq!(pixel(&h, 158, 140), WHITE);
}

#[test]
fn a_quarter_turn_makes_the_bar_lie_down() {
    let mut h = bar();
    click(&mut h, (40.0, 40.0), Modifiers::ALT);
    h.state_mut().tools.sources.slots[0].as_mut().unwrap().angle = 90.0;
    click(&mut h, (140.0, 140.0), Modifiers::NONE);
    assert_eq!(pixel(&h, 155, 140), BLACK);
    assert_eq!(pixel(&h, 140, 155), WHITE);
}

#[test]
fn a_stroke_is_one_undo_step_whatever_the_transform() {
    let mut h = bar();
    click(&mut h, (40.0, 40.0), Modifiers::ALT);
    h.state_mut().tools.sources.slots[0].as_mut().unwrap().angle = 45.0;
    let before = h.state().tab().unwrap().history.applied();
    drag(&mut h, (120.0, 140.0), (160.0, 140.0));
    settle(&mut h);
    assert_eq!(h.state().tab().unwrap().history.applied(), before + 1);
}

#[test]
fn a_selection_still_limits_a_warped_copy() {
    let mut h = bar();
    let mut left = Plane::new(0u8);
    for y in 0..200 {
        for x in 0..145 {
            left.set(x, y, 255);
        }
    }
    h.state_mut().tab_mut().unwrap().doc.selection = Some(left);
    click(&mut h, (40.0, 40.0), Modifiers::ALT);
    h.state_mut().tools.sources.slots[0].as_mut().unwrap().scale = 200.0;
    click(&mut h, (140.0, 140.0), Modifiers::NONE);
    assert_eq!(pixel(&h, 139, 140), BLACK);
    assert_eq!(pixel(&h, 150, 140), WHITE);
}

#[test]
fn the_panel_edits_the_active_source() {
    use egui_kittest::kittest::Queryable;
    let mut h = bar();
    click(&mut h, (40.0, 40.0), Modifiers::ALT);
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::CloneSource);
    h.get_by_label("Flip horizontally").scroll_to_me();
    h.run();
    h.get_by_label("Flip horizontally").click();
    h.run();
    assert!(h.state().tools.sources.slots[0].unwrap().flip);
    h.get_by_label("Reset transform").click();
    h.run();
    assert!(h.state().tools.sources.slots[0].unwrap().is_plain());
    h.get_by_label("Show overlay").click();
    h.run();
    assert!(h.state().tools.sources.overlay);
    h.get_by_label("Clear this source").click();
    h.run();
    assert!(h.state().tools.sources.current().is_none());
}
