//! 0.3 Phase 6: the crop box stays put while the picture moves and turns
//! under it, and Classic Mode does it the other way round.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, RED, choose, click, drag_screen, frames, pixel, screen, settle, with_document};
use egui::{Key, Pos2, Rect, Role, pos2, vec2};
use egui_kittest::kittest::Queryable;
use photogon::tools::Tool;
use photogon::tools::crop::CropBox;
use photogon_core::IRect;

/// White, 640 × 420, with a red square at (100, 100), 60 × 60.
fn cropping() -> App {
    let mut h = with_document(640, 420);
    let area = IRect::new(100, 100, 60, 60);
    let tab = h.state_mut().tab_mut().unwrap();
    let layer = tab.doc.active_layer_mut().unwrap();
    layer.write_canvas8(area, &vec![RED; area.area()]);
    choose(&mut h, Tool::Crop);
    frames(&mut h);
    // A box from (200, 100) to (500, 300), by two of its corners.
    drag_corner(&mut h, (0.0, 0.0), (200.0, 100.0));
    drag_corner(&mut h, (640.0, 420.0), (500.0, 300.0));
    assert_eq!(crop(&h).pixels(), IRect::new(200, 100, 300, 200));
    h
}

fn drag_corner(h: &mut App, from: (f32, f32), to: (f32, f32)) {
    let (a, b) = (screen(h, from.0, from.1), screen(h, to.0, to.1));
    drag_screen(h, a, b);
    h.run_steps(30);
}

fn crop(h: &App) -> CropBox {
    h.state().tools.crop.unwrap()
}

/// Where the box is on the screen.
fn on_screen(h: &App) -> [Pos2; 4] {
    let view = h.state().tab().unwrap().view;
    crop(h).corners().map(|p| view.to_screen(p))
}

fn same(a: [Pos2; 4], b: [Pos2; 4]) -> bool {
    a.iter().zip(&b).all(|(a, b)| a.distance(*b) < 0.6)
}

fn enter(h: &mut App) {
    h.key_press(Key::Enter);
    settle(h);
    h.run_steps(20);
}

#[test]
fn dragging_inside_moves_the_picture_under_a_still_box() {
    let mut h = cropping();
    let before = on_screen(&h);
    let from = screen(&h, 350.0, 200.0);
    drag_screen(&mut h, from, from + vec2(150.0, 40.0));
    assert!(same(before, on_screen(&h)), "the box stays on the screen");
    assert_eq!(crop(&h).pixels(), IRect::new(50, 60, 300, 200));
    enter(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height), (300, 200));
    // The red square was at (100, 100).
    assert_eq!(pixel(&h, 52, 42), RED);
    assert_eq!(pixel(&h, 48, 42), [255; 4]);
    assert_eq!(pixel(&h, 109, 99), RED);
}

#[test]
fn dragging_outside_turns_the_picture_and_esc_puts_the_view_back() {
    let mut h = cropping();
    let view = h.state().tab().unwrap().view;
    let before = on_screen(&h);
    let mid = Rect::from_points(&before).center();
    // From right of the box to below it, a quarter turn clockwise.
    drag_screen(&mut h, mid + vec2(260.0, 0.0), mid + vec2(0.0, 260.0));
    frames(&mut h);
    let turned = h.state().tab().unwrap().view;
    assert!((turned.angle.to_degrees() - 90.0).abs() < 1.0, "{turned:?}");
    assert!((crop(&h).angle.to_degrees() + 90.0).abs() < 1.0);
    let sides = Rect::from_points(&on_screen(&h));
    let was = Rect::from_points(&before);
    assert!(sides.min.distance(was.min) < 1.5 && sides.max.distance(was.max) < 1.5);
    h.key_press(Key::Escape);
    settle(&mut h);
    frames(&mut h);
    let after = h.state().tab().unwrap().view;
    assert_eq!((after.angle, after.zoom), (view.angle, view.zoom));
    // The view as it was before the box was touched: the whole picture.
    assert_eq!(after.center, egui::pos2(320.0, 210.0));
}

#[test]
fn a_turned_crop_cuts_out_what_the_box_showed() {
    let mut h = cropping();
    let mid = Rect::from_points(&on_screen(&h)).center();
    drag_screen(&mut h, mid + vec2(260.0, 0.0), mid + vec2(0.0, 260.0));
    frames(&mut h);
    // Straight up on the screen is left in the picture now: bring the red
    // square, 220 to the left of the box's middle, into the box.
    let mid = Rect::from_points(&on_screen(&h)).center();
    let scale = h.state().tab().unwrap().view.scale();
    drag_screen(&mut h, mid, mid + vec2(0.0, 200.0 * scale));
    frames(&mut h);
    let spot = screen(&h, 130.0, 130.0) - Rect::from_points(&on_screen(&h)).min;
    enter(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height), (300, 200));
    let (x, y) = (spot.x / scale, spot.y / scale);
    assert_eq!(pixel(&h, x as i32, y as i32), RED, "({x}, {y})");
}

#[test]
fn classic_mode_moves_the_box_over_a_still_picture() {
    let mut h = cropping();
    h.get_by_role_and_label(Role::Button, "Crop Options")
        .click();
    frames(&mut h);
    click(&mut h, "Use Classic Mode");
    h.key_press(Key::Escape);
    frames(&mut h);
    choose(&mut h, Tool::Move);
    choose(&mut h, Tool::Crop);
    frames(&mut h);
    let center = h.state().tab().unwrap().view.center;
    drag_corner(&mut h, (200.0, 100.0), (400.0, 300.0));
    let from = screen(&h, 300.0, 200.0);
    drag_screen(&mut h, from, from + vec2(50.0, 20.0));
    let scale = h.state().tab().unwrap().view.scale();
    let want = pos2(200.0 + 50.0 / scale, 100.0 + 20.0 / scale);
    assert!(crop(&h).rect.min.distance(want) < 1.5, "{:?}", crop(&h));
    assert_eq!(h.state().tab().unwrap().view.center, center);
}

#[test]
fn a_double_click_inside_the_box_applies_it() {
    let mut h = cropping();
    let at = screen(&h, 350.0, 200.0);
    common::mouse::double_click(&mut h, at);
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height), (300, 200));
}

#[test]
fn turning_the_picture_starts_the_box_over() {
    let mut h = cropping();
    common::run_command(&mut h, photogon::commands::Command::ImageClockwise);
    frames(&mut h);
    assert_eq!(crop(&h).pixels(), IRect::new(0, 0, 420, 640));
}
