//! The Contextual Task Bar: what it holds for what is at hand, moving it,
//! and turning it off and on.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, frames, run, with_document};
use egui::{PointerButton, vec2};
use egui_kittest::kittest::Queryable;
use photogon::canvas::task_bar::{About, about};
use photogon::commands::Command;
use photogon::tools::Tool;

fn start() -> App {
    let mut h = with_document(100, 80);
    common::choose(&mut h, Tool::Move);
    run(&mut h, Command::BackgroundFromLayer);
    frames(&mut h);
    h
}

fn has(h: &App, name: &str) -> bool {
    h.query_by_label(&format!("Task bar: {name}")).is_some()
}

#[test]
fn a_new_picture_offers_what_a_picture_needs() {
    let h = start();
    assert_eq!(about(h.state()), Some(About::Picture));
    assert!(has(&h, "Select Subject (basic)"));
    assert!(has(&h, "Remove Background (basic)"));
    assert!(!has(&h, "Deselect"));
}

#[test]
fn a_selection_brings_its_own_buttons_and_they_work() {
    let mut h = start();
    run(&mut h, Command::SelectAll);
    frames(&mut h);
    assert_eq!(about(h.state()), Some(About::Selection));
    assert!(has(&h, "Feather…"));
    h.get_by_label("Task bar: Deselect").click();
    frames(&mut h);
    assert!(h.state().tab().unwrap().doc.selection.is_none());
    assert_eq!(about(h.state()), Some(About::Picture));
}

#[test]
fn a_layer_and_its_mask_differ() {
    let mut h = start();
    run(&mut h, Command::NewLayer);
    frames(&mut h);
    assert_eq!(about(h.state()), Some(About::Layer));
    h.get_by_label("Task bar: Add Mask").click();
    frames(&mut h);
    assert_eq!(about(h.state()), Some(About::Mask));
    assert!(has(&h, "Invert Mask"));
    h.get_by_label("Task bar: Delete Mask").click();
    frames(&mut h);
    assert_eq!(about(h.state()), Some(About::Layer));
}

#[test]
fn text_shapes_and_crops_have_theirs() {
    let mut h = start();
    common::text_layer(&mut h, (10.0, 40.0), "Hi");
    frames(&mut h);
    assert_eq!(about(h.state()), Some(About::Text));
    assert!(has(&h, "text color"));
    common::choose(&mut h, Tool::Crop);
    common::drag(&mut h, (10.0, 10.0), (90.0, 70.0));
    frames(&mut h);
    assert_eq!(about(h.state()), Some(About::Crop));
    let before = h.state().tab().unwrap().doc.width;
    h.get_by_label("Task bar: Apply crop").click();
    frames(&mut h);
    common::settle(&mut h);
    assert!(h.state().tab().unwrap().doc.width < before);
    common::choose(&mut h, Tool::Rectangle);
    common::drag(&mut h, (10.0, 10.0), (40.0, 30.0));
    frames(&mut h);
    assert_eq!(about(h.state()), Some(About::Shape));
}

#[test]
fn painting_is_left_alone() {
    let mut h = start();
    common::choose(&mut h, Tool::Brush);
    frames(&mut h);
    assert_eq!(about(h.state()), None);
    assert!(!has(&h, "Select Subject (basic)"));
}

#[test]
fn it_can_be_dragged_pinned_and_put_back() {
    let mut h = start();
    let own = h.get_by_label("Move the task bar").rect().center();
    let off = vec2(-60.0, -80.0);
    common::drag_screen(&mut h, own, own + off);
    frames(&mut h);
    let now = h.get_by_label("Move the task bar").rect().center();
    assert!((now - own - off).length() < 8.0, "{own:?} {now:?}");
    h.get_by_label("More options").click();
    frames(&mut h);
    h.get_by_label("Pin Bar Position").click();
    frames(&mut h);
    run(&mut h, Command::SelectAll);
    frames(&mut h);
    let still = h.get_by_label("Move the task bar").rect().center();
    assert!((still - now).length() < 2.0, "pinned: {now:?} {still:?}");
    h.get_by_label("More options").click();
    frames(&mut h);
    h.get_by_label("Reset Bar Position").click();
    frames(&mut h);
    run(&mut h, Command::Deselect);
    frames(&mut h);
    let back = h.get_by_label("Move the task bar").rect().center();
    assert!((back - own).length() < 2.0, "{own:?} {back:?}");
}

#[test]
fn a_right_click_beside_the_picture_hides_and_shows_it() {
    let mut h = start();
    let beside = h.state().workspace.geometry.canvas.left_top() + vec2(30.0, 60.0);
    for on in [false, true] {
        common::mouse::click_at(&mut h, beside, PointerButton::Secondary);
        frames(&mut h);
        h.get_by_label("Contextual Task Bar").click();
        frames(&mut h);
        assert_eq!(h.state().settings.look.task_bar, on);
        assert_eq!(has(&h, "Select Subject (basic)"), on);
    }
}
