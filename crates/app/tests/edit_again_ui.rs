//! Fade, Toggle Last State and Transform Again.

#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{App, choose, drag, pixel, run_command, settle, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::tools::Tool;
use photogon_core::IRect;
use photogon_core::blend::BlendMode;

fn key(h: &mut App, mods: Modifiers, k: Key) {
    h.key_press_modifiers(mods, k);
    settle(h);
}

fn labels(h: &App) -> Vec<String> {
    let tab = h.state().tab().unwrap();
    tab.history
        .labels()
        .take(tab.history.applied())
        .map(str::to_owned)
        .collect()
}

/// A white picture with the middle filled black, the selection still on.
fn filled() -> App {
    let mut h = with_document(600, 400);
    h.state_mut().foreground = [0, 0, 0, 255];
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (100.0, 100.0), (300.0, 300.0));
    run_command(&mut h, Command::FillForeground);
    h
}

fn fade_to(h: &mut App, percent: f32, mode: BlendMode) {
    key(h, Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    match &mut h.state_mut().dialog {
        Some(Dialog::Fade(d)) => (d.percent, d.mode) = (percent, mode),
        _ => panic!("no Fade dialog"),
    }
    settle(h);
}

#[test]
fn fade_softens_the_last_fill_and_previews_it() {
    let mut h = filled();
    fade_to(&mut h, 50.0, BlendMode::Normal);
    // The canvas shows the result before OK.
    assert_eq!(pixel(&h, 200, 200), [128, 128, 128, 255]);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(pixel(&h, 200, 200), [128, 128, 128, 255]);
    assert_eq!(labels(&h).last().map(String::as_str), Some("Fade Fill"));
    // Undo takes the Fade off, leaving the full fill.
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 200, 200), [0, 0, 0, 255]);
}

#[test]
fn cancelling_fade_puts_the_step_back() {
    let mut h = filled();
    fade_to(&mut h, 20.0, BlendMode::Screen);
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert_eq!(pixel(&h, 200, 200), [0, 0, 0, 255]);
    assert_eq!(labels(&h).last().map(String::as_str), Some("Fill"));
}

#[test]
fn fade_is_only_for_a_pixel_step_just_made() {
    let mut h = filled();
    assert!(Command::Fade.enabled(h.state()));
    run_command(&mut h, Command::Deselect);
    assert!(
        !Command::Fade.enabled(h.state()),
        "after a selection change"
    );
    run_command(&mut h, Command::Undo);
    assert!(!Command::Fade.enabled(h.state()), "after an undo");
}

#[test]
fn ctrl_alt_z_toggles_the_last_state() {
    let mut h = filled();
    let steps = labels(&h).len();
    key(&mut h, Modifiers::COMMAND | Modifiers::ALT, Key::Z);
    assert_eq!(labels(&h).len(), steps - 1);
    assert_eq!(pixel(&h, 200, 200), [255; 4]);
    key(&mut h, Modifiers::COMMAND | Modifiers::ALT, Key::Z);
    assert_eq!(labels(&h).len(), steps);
    assert_eq!(pixel(&h, 200, 200), [0, 0, 0, 255]);
}

fn bounds(h: &App) -> IRect {
    h.state()
        .tab()
        .unwrap()
        .doc
        .active_layer()
        .unwrap()
        .pixel_bounds()
}

/// A shape layer moved 60 pixels right with Free Transform.
fn moved_shape() -> App {
    let mut h = with_document(600, 400);
    choose(&mut h, Tool::Rectangle);
    drag(&mut h, (20.0, 20.0), (60.0, 60.0));
    key(&mut h, Modifiers::COMMAND, Key::T);
    drag(&mut h, (30.0, 30.0), (90.0, 30.0));
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(bounds(&h).x, 80);
    h
}

#[test]
fn transform_again_repeats_the_last_transform() {
    let mut h = moved_shape();
    key(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::T);
    assert_eq!(bounds(&h).x, 140);
    assert_eq!(
        labels(&h).last().map(String::as_str),
        Some("Transform Again")
    );
}

#[test]
fn duplicate_and_transform_again_keeps_the_original() {
    let mut h = moved_shape();
    let layers = h.state().tab().unwrap().doc.rows().len();
    key(
        &mut h,
        Modifiers::COMMAND | Modifiers::ALT | Modifiers::SHIFT,
        Key::T,
    );
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.rows().len(), layers + 1);
    assert_eq!(bounds(&h).x, 140, "the copy moved on");
}
