//! Edit > Fill… and Edit > Stroke… with their Photoshop keys.

#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{App, choose, drag, pixel, run_command, settle, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::{Dialog, FillContents};
use photogon::tools::Tool;

const RED: [u8; 4] = [255, 0, 0, 255];

fn key(h: &mut App, mods: Modifiers, k: Key) {
    h.key_press_modifiers(mods, k);
    settle(h);
}

fn ok(h: &mut App) {
    h.get_by_label("OK").click();
    settle(h);
}

fn selected_square(h: &mut App) {
    choose(h, Tool::RectSelect);
    drag(h, (100.0, 100.0), (300.0, 300.0));
}

#[test]
fn shift_f5_and_shift_backspace_open_fill() {
    let mut h = with_document(600, 400);
    for k in [Key::F5, Key::Backspace] {
        key(&mut h, Modifiers::SHIFT, k);
        assert!(matches!(h.state().dialog, Some(Dialog::Fill(_))), "{k:?}");
        h.state_mut().dialog = None;
        settle(&mut h);
    }
}

#[test]
fn fill_fills_the_selection_with_the_chosen_contents() {
    let mut h = with_document(600, 400);
    selected_square(&mut h);
    run_command(&mut h, Command::FillDialog);
    match &mut h.state_mut().dialog {
        Some(Dialog::Fill(d)) => {
            d.contents = FillContents::Black;
            d.percent = 50.0;
        }
        _ => panic!("no Fill dialog"),
    }
    settle(&mut h);
    ok(&mut h);
    assert_eq!(pixel(&h, 200, 200), [128, 128, 128, 255]);
    assert_eq!(pixel(&h, 400, 200), [255; 4]);
    assert_eq!(
        h.state().tab().unwrap().history.labels().last(),
        Some("Fill")
    );
}

#[test]
fn alt_shift_backspace_keeps_transparency() {
    let mut h = with_document(600, 400);
    run_command(&mut h, Command::NewLayer);
    h.state_mut().foreground = RED;
    selected_square(&mut h);
    run_command(&mut h, Command::FillForeground);
    run_command(&mut h, Command::Deselect);
    h.state_mut().foreground = [0, 0, 255, 255];
    key(&mut h, Modifiers::ALT | Modifiers::SHIFT, Key::Backspace);
    let layer = h.state().tab().unwrap().doc.active_layer().unwrap();
    assert_eq!(layer.pixel8(200, 200), [0, 0, 255, 255]);
    assert_eq!(layer.pixel8(400, 200)[3], 0, "empty pixels stay empty");
}

#[test]
fn stroke_draws_along_the_selection_edge() {
    let mut h = with_document(600, 400);
    assert!(
        !Command::StrokeDialog.enabled(h.state()),
        "needs a selection"
    );
    selected_square(&mut h);
    h.state_mut().foreground = RED;
    run_command(&mut h, Command::StrokeDialog);
    if let Some(Dialog::Stroke(d)) = &mut h.state_mut().dialog {
        d.width = 6.0;
    }
    settle(&mut h);
    ok(&mut h);
    assert_eq!(pixel(&h, 100, 200), RED);
    assert_eq!(pixel(&h, 97, 200), RED, "centered on the edge");
    assert_eq!(pixel(&h, 200, 200), [255; 4]);
}

#[test]
fn content_aware_fill_replaces_the_selection() {
    let mut h = with_document(600, 400);
    h.state_mut().foreground = RED;
    selected_square(&mut h);
    run_command(&mut h, Command::FillForeground);
    run_command(&mut h, Command::FillDialog);
    if let Some(Dialog::Fill(d)) = &mut h.state_mut().dialog {
        d.contents = FillContents::ContentAware;
    }
    settle(&mut h);
    ok(&mut h);
    settle(&mut h);
    // The red square is replaced with the white around it.
    let p = pixel(&h, 200, 200);
    assert!(p[1] > 200 && p[2] > 200, "{p:?}");
}
