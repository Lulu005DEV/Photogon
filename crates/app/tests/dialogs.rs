//! 0.2 Phase 1: command search, the New Layer dialog and Preferences.

#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{App, run_command, settle, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::{Dialog, palette};
use photogon_core::blend::BlendMode;

const CTRL: Modifiers = Modifiers::COMMAND;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

fn press(h: &mut App, mods: Modifiers, key: Key) {
    h.key_press_modifiers(mods, key);
    settle(h);
}

/// The dialog's text box; the Layers panel has a search box of its own.
fn dialog_input(h: &App) -> egui_kittest::Node<'_> {
    h.get_all_by_role(egui::Role::TextInput).last().unwrap()
}

/// Types into the shortcut filter in Preferences.
fn filter_commands(h: &mut App, text: &str) {
    // A new dialog takes a few frames to find its size and place.
    common::frames(h);
    h.get_by_role_and_label(egui::Role::Button, "Keyboard Shortcuts")
        .click();
    common::frames(h);
    h.get_by_role_and_label(egui::Role::TextInput, "Shortcuts")
        .click();
    h.step();
    h.get_by_role_and_label(egui::Role::TextInput, "Shortcuts")
        .type_text(text);
    // The dialog shrinks and re-centres as the list narrows; let it settle.
    for _ in 0..4 {
        h.step();
    }
}

fn layers(h: &App) -> usize {
    h.state().tab().unwrap().doc.layer_count()
}

#[test]
fn search_finds_commands_by_any_words_of_their_name() {
    let found = palette::matches("visible merge");
    assert!(found.contains(&Command::MergeVisible));
    assert!(!found.contains(&Command::MergeDown));
    assert!(!palette::matches("").contains(&Command::CommandSearch));
    assert!(palette::matches("zzzz").is_empty());
}

#[test]
fn ctrl_f_opens_search_and_enter_runs_the_first_match() {
    let mut h = with_document(80, 60);
    run_command(&mut h, Command::NewLayer);
    let before = layers(&h);
    press(&mut h, CTRL, Key::F);
    assert!(matches!(h.state().dialog, Some(Dialog::Palette(_))));
    dialog_input(&h).type_text("flatten");
    h.step();
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert!(
        h.state().dialog.is_none(),
        "the search closes after running"
    );
    assert!(layers(&h) < before, "Flatten Image ran");
}

#[test]
fn search_does_not_run_a_command_that_cannot_run() {
    let mut h = with_document(80, 60);
    // Nothing is selected, so Feather is unavailable.
    press(&mut h, CTRL, Key::F);
    dialog_input(&h).type_text("feather");
    h.step();
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert!(
        matches!(h.state().dialog, Some(Dialog::Palette(_))),
        "stays open"
    );
}

#[test]
fn ctrl_shift_n_opens_new_layer_and_ok_applies_the_choices() {
    let mut h = with_document(80, 60);
    let before = layers(&h);
    press(&mut h, CTRL_SHIFT, Key::N);
    let Some(Dialog::NewLayer(dialog)) = &mut h.state_mut().dialog else {
        panic!("the New Layer dialog should be open");
    };
    dialog.name = "Highlights".into();
    dialog.blend = BlendMode::Multiply;
    dialog.percent = 40.0;
    dialog.label = 5;
    h.step();
    h.get_by_role_and_label(egui::Role::Button, "OK").click();
    settle(&mut h);
    assert_eq!(layers(&h), before + 1);
    let doc = &h.state().tab().unwrap().doc;
    let layer = doc.active_layer().unwrap();
    assert_eq!(layer.props.name, "Highlights");
    assert_eq!(layer.props.blend, BlendMode::Multiply);
    assert!((layer.props.opacity - 0.4).abs() < 1e-3);
    assert_eq!(layer.props.label, 5);
}

#[test]
fn cancelling_new_layer_adds_nothing_and_undo_removes_it() {
    let mut h = with_document(80, 60);
    let before = layers(&h);
    run_command(&mut h, Command::NewLayerDialog);
    h.get_by_role_and_label(egui::Role::Button, "Cancel")
        .click();
    settle(&mut h);
    assert_eq!(layers(&h), before);
    run_command(&mut h, Command::NewLayerDialog);
    h.get_by_role_and_label(egui::Role::Button, "OK").click();
    settle(&mut h);
    assert_eq!(layers(&h), before + 1);
    press(&mut h, CTRL, Key::Z);
    assert_eq!(layers(&h), before, "one undo step");
}

#[test]
fn a_shortcut_changed_in_preferences_takes_effect_at_once() {
    let ctrl_alt = CTRL.plus(Modifiers::ALT);
    let mut h = with_document(80, 60);
    run_command(&mut h, Command::Preferences);
    assert!(matches!(h.state().dialog, Some(Dialog::Preferences(_))));
    filter_commands(&mut h, "New Layer…");
    h.get_by_label("Ctrl+Shift+N").click();
    h.step();
    h.step();
    h.get_by_label("Press keys…");
    press(&mut h, ctrl_alt, Key::K);
    let keys = h.state().keymap.shortcuts(Command::NewLayerDialog).to_vec();
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0].logical_key, Key::K);
    h.get_by_role_and_label(egui::Role::Button, "OK").click();
    settle(&mut h);
    press(&mut h, CTRL_SHIFT, Key::N);
    assert!(
        h.state().dialog.is_none(),
        "the old shortcut no longer works"
    );
    press(&mut h, ctrl_alt, Key::K);
    assert!(matches!(h.state().dialog, Some(Dialog::NewLayer(_))));
}

#[test]
fn escape_cancels_a_shortcut_capture_without_closing_preferences() {
    let mut h = with_document(80, 60);
    run_command(&mut h, Command::Preferences);
    filter_commands(&mut h, "New Layer…");
    h.get_by_label("Ctrl+Shift+N").click();
    h.step();
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(matches!(h.state().dialog, Some(Dialog::Preferences(_))));
    assert_eq!(
        h.state().keymap.shortcuts(Command::NewLayerDialog),
        Command::NewLayerDialog.shortcuts()
    );
}
