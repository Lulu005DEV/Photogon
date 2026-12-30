//! Skew, Distort, Perspective, Warp, Puppet Warp and Perspective Warp,
//! used through the canvas and the options bar.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, drag, harness, pixel, run, settle, steps, with_block};
use egui::Key;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon_core::IRect;

fn alpha(h: &App, x: i32, y: i32) -> u8 {
    pixel(h, x, y)[3]
}

fn finish(h: &mut App) {
    h.key_press(Key::Enter);
    settle(h);
    assert!(h.state().transform.is_none());
}

#[test]
fn skew_slides_an_edge_along_itself() {
    let mut h = with_block();
    run(&mut h, Command::TransformSkew);
    assert!(h.state().transform.is_some());
    drag(&mut h, (80.0, 30.0), (110.0, 30.0));
    finish(&mut h);
    // The top edge went 30 to the right and the bottom did not move.
    assert_eq!(alpha(&h, 45, 32), 0);
    assert_eq!(alpha(&h, 140, 32), 255);
    assert_eq!(alpha(&h, 45, 88), 255);
    assert_eq!(steps(&h), 1, "one step in the history");
    run(&mut h, Command::Undo);
    assert_eq!(alpha(&h, 45, 32), 255);
}

#[test]
fn perspective_leans_both_ends_of_an_edge_together() {
    let mut h = with_block();
    run(&mut h, Command::TransformPerspective);
    drag(&mut h, (40.0, 30.0), (60.0, 30.0));
    finish(&mut h);
    // The top-left corner went right by 20 and the top-right went left by 20.
    assert_eq!(alpha(&h, 45, 32), 0);
    assert_eq!(alpha(&h, 65, 32), 255);
    assert_eq!(alpha(&h, 110, 32), 0);
    assert_eq!(alpha(&h, 45, 88), 255, "the bottom stays");
    assert_eq!(steps(&h), 1);
}

#[test]
fn distort_moves_one_corner_on_its_own() {
    let mut h = with_block();
    run(&mut h, Command::TransformDistort);
    drag(&mut h, (120.0, 90.0), (160.0, 90.0));
    finish(&mut h);
    assert_eq!(alpha(&h, 150, 88), 255, "the bottom edge now reaches 160");
    assert_eq!(alpha(&h, 150, 32), 0, "the top edge did not");
    assert_eq!(alpha(&h, 45, 32), 255);
}

#[test]
fn crossed_corners_cannot_be_applied() {
    let mut h = with_block();
    run(&mut h, Command::TransformDistort);
    drag(&mut h, (40.0, 30.0), (150.0, 60.0));
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(h.state().transform.is_some(), "still waiting");
    assert!(h.state().status.contains("cross"));
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(steps(&h), 0);
}

#[test]
fn warp_pulls_the_surface_towards_a_control_point() {
    let mut h = with_block();
    run(&mut h, Command::TransformWarp);
    // The second control point of the top row sits a third of the way along.
    drag(&mut h, (66.0, 30.0), (66.0, 10.0));
    finish(&mut h);
    assert_eq!(alpha(&h, 80, 26), 255, "the top edge bulges upwards");
    assert_eq!(alpha(&h, 80, 40), 255);
    assert_eq!(alpha(&h, 45, 88), 255);
    assert_eq!(steps(&h), 1);
}

#[test]
fn puppet_warp_moves_the_picture_by_a_pin() {
    let mut h = with_block();
    run(&mut h, Command::PuppetWarp);
    drag(&mut h, (60.0, 60.0), (100.0, 60.0));
    assert_eq!(h.state().transform.as_ref().unwrap().pins.len(), 1);
    finish(&mut h);
    assert_eq!(alpha(&h, 140, 60), 255, "one pin carries the whole block");
    assert_eq!(alpha(&h, 45, 60), 0);
    assert_eq!(steps(&h), 1);
}

#[test]
fn puppet_pins_can_be_removed_from_the_bar() {
    let mut h = with_block();
    run(&mut h, Command::PuppetWarp);
    drag(&mut h, (60.0, 60.0), (60.0, 60.0));
    h.get_by_label("Remove pin").click();
    settle(&mut h);
    assert!(h.state().transform.as_ref().unwrap().pins.is_empty());
}

#[test]
fn perspective_warp_marks_a_plane_then_moves_its_corners() {
    let mut h = with_block();
    run(&mut h, Command::PerspectiveWarp);
    assert!(h.state().transform.as_ref().unwrap().laying_out);
    h.key_press(Key::W);
    settle(&mut h);
    assert!(!h.state().transform.as_ref().unwrap().laying_out);
    // The marked plane's top-right corner is at (104, 42).
    drag(&mut h, (104.0, 42.0), (124.0, 42.0));
    finish(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_ne!(
        doc.active_layer().unwrap().pixel_bounds(),
        IRect::new(40, 30, 80, 60)
    );
    assert_eq!(steps(&h), 1);
}

#[test]
fn bending_commands_wait_for_something_to_bend() {
    let h = harness();
    for command in [
        Command::TransformSkew,
        Command::TransformDistort,
        Command::TransformPerspective,
        Command::TransformWarp,
        Command::PuppetWarp,
        Command::PerspectiveWarp,
        Command::ContentAwareScale,
        Command::TransformSelectionHandles,
        Command::RotateCanvasAny,
        Command::TrimImage,
        Command::RevealAll,
    ] {
        assert!(!command.enabled(h.state()), "{command:?} without a picture");
    }
}

#[test]
fn the_mode_changes_from_the_bar_and_keeps_what_was_done() {
    use photogon::transforming::Mode;
    let mut h = with_block();
    run(&mut h, Command::TransformDistort);
    drag(&mut h, (120.0, 90.0), (160.0, 90.0));
    h.get_by_role_and_label(egui::Role::ComboBox, "Transform mode")
        .click();
    settle(&mut h);
    h.get_by_label("Warp").click();
    settle(&mut h);
    let s = h.state().transform.as_ref().unwrap();
    assert_eq!(s.mode, Mode::Warp);
    // The bottom right control point is where the corner was dragged to.
    assert_eq!(s.grid.points[15], [160.0, 90.0]);
    // Going on to a mode that cannot carry the corners starts from the box.
    h.get_by_role_and_label(egui::Role::ComboBox, "Transform mode")
        .click();
    settle(&mut h);
    h.get_by_label("Puppet Warp").click();
    settle(&mut h);
    let s = h.state().transform.as_ref().unwrap();
    assert_eq!(s.mode, Mode::Puppet);
    assert_eq!(s.grid.points[15], [120.0, 90.0]);
}
