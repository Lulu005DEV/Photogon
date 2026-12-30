//! The Layer Style window, style copy and paste, and Define Pattern.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run_command, settle, with_document};
use egui::Role;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::tools::Tool;

const WHITE: [u8; 4] = [255; 4];

/// A white page with a black square (40..160) on its own layer.
fn square() -> App {
    let mut h = with_document(200, 200);
    run_command(&mut h, Command::NewLayer);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (40.0, 40.0), (160.0, 160.0));
    run_command(&mut h, Command::FillForeground);
    run_command(&mut h, Command::Deselect);
    h
}

fn effects(h: &App) -> photogon_core::doc::LayerEffects {
    let doc = &h.state().tab().unwrap().doc;
    doc.active_layer().unwrap().props.effects.clone()
}

fn open_window(h: &mut App) {
    run_command(h, Command::LayerStyle);
    assert!(matches!(h.state().dialog, Some(Dialog::Style(_))));
}

fn tick(h: &mut App, label: &str) {
    h.get_by_role_and_label(Role::CheckBox, label).click();
    settle(h);
}

fn undo_steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

#[test]
fn ticking_an_effect_previews_and_ok_is_one_undo_step() {
    let mut h = square();
    let before = undo_steps(&h);
    open_window(&mut h);
    assert_eq!(pixel(&h, 100, 163), WHITE);
    tick(&mut h, "Drop Shadow");
    assert_ne!(pixel(&h, 100, 163), WHITE, "the shadow shows while open");
    assert_eq!(undo_steps(&h), before, "a preview is not an undo step");

    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().dialog.is_none());
    assert_eq!(effects(&h).drop_shadow.len(), 1);
    assert_eq!(undo_steps(&h), before + 1);
    assert_ne!(pixel(&h, 100, 163), WHITE);

    run_command(&mut h, Command::Undo);
    assert!(effects(&h).drop_shadow.is_empty());
    assert_eq!(pixel(&h, 100, 163), WHITE);
    run_command(&mut h, Command::Redo);
    assert_ne!(pixel(&h, 100, 163), WHITE);
}

#[test]
fn cancel_puts_everything_back() {
    let mut h = square();
    let before = undo_steps(&h);
    open_window(&mut h);
    tick(&mut h, "Drop Shadow");
    tick(&mut h, "Outer Glow");
    let bottom = h.get_by_label("Cancel").rect().max.y;
    assert!(
        bottom < 860.0,
        "the buttons stay on screen, not at {bottom}"
    );
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert!(h.state().dialog.is_none());
    assert!(effects(&h).is_empty());
    assert_eq!(undo_steps(&h), before);
    assert_eq!(pixel(&h, 100, 163), WHITE);
}

#[test]
fn an_effect_can_have_several_copies() {
    let mut h = square();
    open_window(&mut h);
    tick(&mut h, "Drop Shadow");
    h.get_by_label("Add another Drop Shadow").click();
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(effects(&h).drop_shadow.len(), 2);
}

#[test]
fn a_style_fills_the_window_and_clear_all_empties_it() {
    let mut h = square();
    open_window(&mut h);
    h.get_by_label("Styles").click();
    settle(&mut h);
    h.get_by_label("Style Soft drop shadow").click();
    settle(&mut h);
    assert_ne!(pixel(&h, 100, 165), WHITE, "the preset previews");
    h.get_by_label("Effects menu").click();
    settle(&mut h);
    h.get_by_label("Clear All Effects").click();
    settle(&mut h);
    assert_eq!(pixel(&h, 100, 165), WHITE);
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert!(effects(&h).is_empty());
}

#[test]
fn style_copy_paste_and_clear() {
    let mut h = square();
    assert!(!Command::CopyStyle.enabled(h.state()), "nothing to copy");
    assert!(!Command::ClearStyle.enabled(h.state()));
    run_command(&mut h, Command::StyleStroke);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(Command::CopyStyle.enabled(h.state()));
    assert!(
        !Command::PasteStyle.enabled(h.state()),
        "nothing copied yet"
    );
    run_command(&mut h, Command::CopyStyle);
    assert!(Command::PasteStyle.enabled(h.state()));

    run_command(&mut h, Command::NewLayer);
    assert!(effects(&h).is_empty());
    run_command(&mut h, Command::PasteStyle);
    assert_eq!(effects(&h).stroke.len(), 1);
    run_command(&mut h, Command::Undo);
    assert!(effects(&h).is_empty());
    run_command(&mut h, Command::Redo);
    run_command(&mut h, Command::ClearStyle);
    assert!(effects(&h).is_empty());
}

#[test]
fn the_effects_mark_in_the_layer_list_opens_the_window() {
    let mut h = square();
    run_command(&mut h, Command::StyleStroke);
    h.get_by_label("OK").click();
    settle(&mut h);
    let mark = h.get_by_label("Style of Layer 1").rect().center();
    common::mouse::double_click(&mut h, mark);
    settle(&mut h);
    assert!(matches!(h.state().dialog, Some(Dialog::Style(_))));
    h.get_by_label("Cancel").click();
    settle(&mut h);
}

#[test]
fn a_group_can_be_styled() {
    let mut h = square();
    run_command(&mut h, Command::GroupLayers);
    assert!(Command::LayerStyle.enabled(h.state()));
    open_window(&mut h);
    tick(&mut h, "Stroke");
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(effects(&h).stroke.len(), 1);
    assert_ne!(pixel(&h, 38, 100), WHITE, "the group's stroke is drawn");
}

#[test]
fn define_pattern_stores_the_selection_and_can_be_undone() {
    let mut h = square();
    let patterns = |h: &App| h.state().tab().unwrap().doc.extras.patterns.len();
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (50.0, 50.0), (82.0, 82.0));
    run_command(&mut h, Command::DefinePattern);
    assert_eq!(patterns(&h), 1);
    run_command(&mut h, Command::Undo);
    assert_eq!(patterns(&h), 0);
    run_command(&mut h, Command::Redo);
    assert_eq!(patterns(&h), 1);
}

#[test]
fn define_pattern_refuses_a_huge_area_and_says_so() {
    let mut h = with_document(4200, 16);
    run_command(&mut h, Command::DefinePattern);
    assert_eq!(h.state().tab().unwrap().doc.extras.patterns.len(), 0);
    assert!(h.state().status.contains("at most"), "{}", h.state().status);
}
