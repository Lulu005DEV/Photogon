//! 0.3 Phase 6: the transform bar (skew, linked sizes, Warp, the reference
//! point), its right-click menu, and Show Transform Controls.

#![allow(clippy::unwrap_used)]

mod common;

use common::layer_rows::picture;
use common::mouse::{click_at, hold_drag, let_go};
use common::{App, alpha_at, choose, click, drag, fields::type_into, frames, run, screen, settle};
use egui::accesskit::Role;
use egui::{Key, Modifiers, PointerButton, vec2};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon::transforming::{Mode, Only, Session};
use photogon_core::{Document, IRect};

/// 640 × 420, transparent, with a red block from (200, 100) to (440, 280).
fn big_block() -> App {
    let mut h = common::harness();
    let mut doc = Document::new(640, 420, None);
    let area = IRect::new(200, 100, 240, 180);
    doc.active_layer_mut()
        .unwrap()
        .write_canvas8(area, &vec![common::RED; area.area()]);
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    h
}

fn session(h: &App) -> &Session {
    h.state().transform.as_ref().unwrap()
}

fn finish(h: &mut App) {
    h.key_press(Key::Enter);
    settle(h);
    assert!(h.state().transform.is_none());
}

/// Opens the right-click menu in the middle of the block.
fn menu(h: &mut App, entry: &str) {
    let at = screen(h, 320.0, 190.0);
    click_at(h, at, PointerButton::Secondary);
    h.get_by_role_and_label(Role::Button, entry).click();
    settle(h);
}

fn number(h: &mut App, field: &str, value: &str) {
    // The Properties panel has a W and an H of its own.
    common::only_panels(h, &[]);
    type_into(h, field, value);
    h.key_press(Key::Enter);
    frames(h);
    settle(h);
}

#[test]
fn a_horizontal_skew_leans_the_box_about_its_middle() {
    let mut h = big_block();
    run(&mut h, Command::FreeTransform);
    number(&mut h, "H:", "45");
    assert!((session(&h).params.skew.x.to_degrees() - 45.0).abs() < 0.01);
    finish(&mut h);
    // The bottom goes right by 90 and the top left by 90.
    assert_eq!(alpha_at(&h, 130, 104), 255);
    assert_eq!(alpha_at(&h, 400, 104), 0);
    assert_eq!(alpha_at(&h, 510, 276), 255);
    assert_eq!(alpha_at(&h, 240, 276), 0);
    assert_eq!(alpha_at(&h, 320, 190), 255);
}

#[test]
fn linked_sizes_change_together_until_the_chain_is_off() {
    let mut h = big_block();
    run(&mut h, Command::FreeTransform);
    number(&mut h, "W", "50");
    assert_eq!(session(&h).params.scale, vec2(0.5, 0.5));
    click(&mut h, "Link width and height");
    number(&mut h, "W", "100");
    assert_eq!(session(&h).params.scale, vec2(1.0, 0.5));
    // Off, a corner is free too: it goes where it is dragged.
    drag(&mut h, (440.0, 235.0), (500.0, 235.0));
    let scale = session(&h).params.scale;
    assert!((scale.x - 1.25).abs() < 0.01, "{scale:?}");
    assert!((scale.y - 0.5).abs() < 0.01, "{scale:?}");
}

#[test]
fn the_menu_turns_and_mirrors() {
    let mut h = big_block();
    run(&mut h, Command::FreeTransform);
    menu(&mut h, "Rotate 90° Clockwise");
    // 240 × 180 about (320, 190) is now 180 × 240.
    assert!((session(&h).params.angle.to_degrees() - 90.0).abs() < 0.01);
    menu(&mut h, "Rotate 90° Counter Clockwise");
    assert_eq!(session(&h).params.angle, 0.0);
    menu(&mut h, "Flip Horizontal");
    assert_eq!(session(&h).params.scale, vec2(-1.0, 1.0));
    menu(&mut h, "Flip Vertical");
    assert_eq!(session(&h).params.scale, vec2(-1.0, -1.0));
    menu(&mut h, "Rotate 180°");
    menu(&mut h, "Rotate 90° Clockwise");
    finish(&mut h);
    assert_eq!(alpha_at(&h, 320, 75), 255);
    assert_eq!(alpha_at(&h, 215, 190), 0);
    assert_eq!(alpha_at(&h, 235, 190), 255);
}

#[test]
fn scale_and_rotate_do_one_thing_each() {
    let mut h = big_block();
    run(&mut h, Command::FreeTransform);
    menu(&mut h, "Rotate");
    assert_eq!(session(&h).only, Only::Rotate);
    // Even inside the box a drag turns.
    drag(&mut h, (420.0, 190.0), (320.0, 290.0));
    let p = session(&h).params;
    assert!((p.angle.to_degrees() - 90.0).abs() < 1.0, "{p:?}");
    menu(&mut h, "Scale");
    drag(&mut h, (600.0, 400.0), (610.0, 400.0));
    let moved = session(&h).params;
    assert_eq!(moved.angle, p.angle, "outside no longer turns");
    menu(&mut h, "Free Transform");
    assert_eq!(session(&h).only, Only::Anything);
}

#[test]
fn a_distorted_box_goes_on_in_free_transform() {
    let mut h = big_block();
    run(&mut h, Command::TransformDistort);
    drag(&mut h, (440.0, 280.0), (500.0, 280.0));
    menu(&mut h, "Free Transform");
    assert_eq!(session(&h).mode, Mode::Free);
    assert_eq!(session(&h).size(), vec2(300.0, 180.0));
    drag(&mut h, (300.0, 150.0), (300.0, 190.0));
    finish(&mut h);
    // Down by 40, and still wider at the bottom.
    assert_eq!(alpha_at(&h, 485, 316), 255);
    assert_eq!(alpha_at(&h, 485, 146), 0);
    assert_eq!(alpha_at(&h, 210, 120), 0);
    assert_eq!(common::steps(&h), 1);
}

#[test]
fn the_warp_button_keeps_the_warp_when_it_goes_back() {
    let mut h = big_block();
    run(&mut h, Command::FreeTransform);
    click(&mut h, "Switch between Free Transform and Warp");
    settle(&mut h);
    assert_eq!(session(&h).mode, Mode::Warp);
    drag(&mut h, (280.0, 100.0), (280.0, 40.0));
    click(&mut h, "Switch between Free Transform and Warp");
    settle(&mut h);
    assert_eq!(session(&h).mode, Mode::Free);
    assert!(session(&h).size().y > 195.0, "the bulge counts");
    menu(&mut h, "Flip Vertical");
    finish(&mut h);
    let bounds = {
        let doc = &h.state().tab().unwrap().doc;
        doc.active_layer().unwrap().pixel_bounds()
    };
    // The bulge now hangs from the bottom.
    assert_eq!(alpha_at(&h, 280, bounds.bottom() - 6), 255);
    assert_eq!(alpha_at(&h, 280, bounds.y + 3), 255);
    assert_eq!(alpha_at(&h, 430, bounds.bottom() - 6), 0);
}

#[test]
fn the_reference_point_shows_and_moves_only_when_ticked() {
    let mut h = big_block();
    run(&mut h, Command::FreeTransform);
    // Unticked, the middle of the box is just part of it.
    drag(&mut h, (320.0, 190.0), (340.0, 190.0));
    assert_eq!(session(&h).pivot, egui::Vec2::ZERO);
    assert_eq!(session(&h).params.center, egui::pos2(340.0, 190.0));
    click(&mut h, "Show reference point");
    drag(&mut h, (340.0, 190.0), (460.0, 280.0));
    assert_eq!(session(&h).pivot, vec2(1.0, 1.0));
    assert_eq!(session(&h).params.center, egui::pos2(340.0, 190.0));
    click(&mut h, "Show reference point");
    assert_eq!(session(&h).pivot, egui::Vec2::ZERO);
}

#[test]
fn transform_controls_wait_until_a_handle_is_grabbed() {
    let mut h = big_block();
    choose(&mut h, Tool::Move);
    frames(&mut h);
    assert!(h.state().tools.options.transform.controls, "from the start");
    assert!(h.state().transform.is_none(), "they only wait");
    // Dragging the layer still just moves it.
    drag(&mut h, (260.0, 150.0), (270.0, 150.0));
    assert!(h.state().transform.is_none());
    let bounds = |h: &App| {
        let doc = &h.state().tab().unwrap().doc;
        doc.active_layer().unwrap().pixel_bounds()
    };
    assert_eq!(bounds(&h).x, 210);
    // The right edge handle: from (450, 190) to (570, 190).
    drag(&mut h, (450.0, 190.0), (570.0, 190.0));
    assert_eq!(session(&h).params.scale, vec2(1.5, 1.0));
    finish(&mut h);
    assert_eq!(bounds(&h), IRect::new(210, 100, 360, 180));
    // Just outside a corner turns.
    let (a, b) = (screen(&h, 582.0, 292.0), screen(&h, 540.0, 320.0));
    hold_drag(&mut h, a, b, PointerButton::Primary, Modifiers::NONE);
    let_go(&mut h, b, PointerButton::Primary);
    assert!(session(&h).params.angle.abs() > 0.02);
    h.key_press(Key::Escape);
    settle(&mut h);
}

#[test]
fn commit_and_cancel_sit_at_the_right_end_of_the_bar() {
    let (mut h, _) = picture();
    run(&mut h, Command::FreeTransform);
    let at = |h: &App, name: &str| h.get_by_role_and_label(Role::Button, name).rect();
    let (ok, no) = (at(&h, "Apply (Enter)"), at(&h, "Cancel (Esc)"));
    assert!(no.right() <= ok.left());
    assert!(ok.right() > 1360.0 - 90.0, "{ok:?}");
    h.get_by_label("Cancel (Esc)").click();
    settle(&mut h);
    assert!(h.state().transform.is_none());
}

#[test]
fn escape_closes_an_open_list_before_it_cancels_the_transform() {
    let mut h = big_block();
    run(&mut h, Command::FreeTransform);
    let list = |h: &App| {
        h.get_by_role_and_label(Role::ComboBox, "Interpolation")
            .rect()
    };
    let at = list(&h).center();
    click_at(&mut h, at, PointerButton::Primary);
    assert!(h.query_by_label("Bicubic Sharper").is_some());
    h.key_press(Key::Escape);
    frames(&mut h);
    assert!(h.query_by_label("Bicubic Sharper").is_none());
    assert!(h.state().transform.is_some(), "only the list went");
    h.key_press(Key::Escape);
    frames(&mut h);
    assert!(h.state().transform.is_none());
}
