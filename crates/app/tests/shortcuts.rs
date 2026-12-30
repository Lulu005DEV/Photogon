//! 0.2 Phase 1: shortcuts match their modifiers exactly.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, pixel, run_command, settle, with_document};
use egui::{Key, Modifiers};
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon_core::IRect;
use photogon_core::select::{self, SelectOp};

const CTRL: Modifiers = Modifiers::COMMAND;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
const CTRL_ALT: Modifiers = Modifiers::COMMAND.plus(Modifiers::ALT);
const CTRL_ALT_SHIFT: Modifiers = CTRL_ALT.plus(Modifiers::SHIFT);

fn press(h: &mut App, mods: Modifiers, key: Key) {
    h.key_press_modifiers(mods, key);
    settle(h);
}

fn select_square(h: &mut App) {
    let tab = h.state_mut().tab_mut().unwrap();
    let shape = select::rectangle(IRect::new(20, 20, 30, 30), tab.doc.canvas());
    select::apply(&mut tab.doc, shape, SelectOp::Replace, 0.0);
}

fn layer_count(h: &App) -> usize {
    h.state().tab().unwrap().doc.layer_count()
}

fn has_selection(h: &App) -> bool {
    h.state().tab().unwrap().doc.selection.is_some()
}

#[test]
fn ctrl_shift_d_reselects_and_is_not_deselect() {
    let mut h = with_document(200, 100);
    press(&mut h, CTRL, Key::A);
    assert!(has_selection(&h));
    // Ctrl+Shift+D must not fall through to Ctrl+D.
    press(&mut h, CTRL_SHIFT, Key::D);
    assert!(has_selection(&h), "Reselect is unavailable while selected");
    press(&mut h, CTRL, Key::D);
    assert!(!has_selection(&h));
    press(&mut h, CTRL_SHIFT, Key::D);
    assert!(has_selection(&h), "Reselect brings the selection back");
}

#[test]
fn ctrl_shift_j_cuts_a_new_layer_and_ctrl_j_still_copies() {
    let mut h = with_document(200, 100);
    select_square(&mut h);
    press(&mut h, CTRL_SHIFT, Key::J);
    assert_eq!(layer_count(&h), 2);
    assert_eq!(
        pixel(&h, 30, 30),
        [255; 4],
        "the new layer holds the pixels"
    );
    let doc = &h.state().tab().unwrap().doc;
    let background = *doc.root().first().unwrap();
    let hole = doc
        .layer(background)
        .unwrap()
        .read_canvas8(IRect::new(30, 30, 1, 1));
    assert_eq!(hole[0][3], 0, "cut leaves a hole behind");
    // Ctrl+J copies and leaves the source alone.
    let mut h = with_document(200, 100);
    select_square(&mut h);
    press(&mut h, CTRL, Key::J);
    let doc = &h.state().tab().unwrap().doc;
    let background = *doc.root().first().unwrap();
    assert_eq!(
        doc.layer(background)
            .unwrap()
            .read_canvas8(IRect::new(30, 30, 1, 1))[0][3],
        255
    );
}

#[test]
fn an_unbound_combination_does_nothing() {
    let mut h = with_document(200, 100);
    let before = layer_count(&h);
    // Ctrl+Shift+J without a selection: neither Duplicate nor anything else.
    press(&mut h, CTRL_SHIFT, Key::J);
    assert_eq!(layer_count(&h), before);
    assert!(!Command::LayerViaCut.enabled(h.state()));
}

#[test]
fn stamp_visible_and_stamp_selected_have_their_own_keys() {
    let mut h = with_document(200, 100);
    run_command(&mut h, Command::NewLayer);
    let before = layer_count(&h);
    press(&mut h, CTRL_ALT_SHIFT, Key::E);
    assert_eq!(
        layer_count(&h),
        before + 1,
        "Ctrl+Alt+Shift+E stamps everything"
    );
    assert_eq!(pixel(&h, 5, 5), [255; 4]);
    let after_visible = layer_count(&h);
    press(&mut h, CTRL_ALT, Key::E);
    assert_eq!(
        layer_count(&h),
        after_visible + 1,
        "Ctrl+Alt+E stamps the selection"
    );
}

#[test]
fn ctrl_shift_e_merges_visible_and_export_moved() {
    let mut h = with_document(200, 100);
    run_command(&mut h, Command::NewLayer);
    assert_eq!(layer_count(&h), 2);
    press(&mut h, CTRL_SHIFT, Key::E);
    assert_eq!(layer_count(&h), 1);
    assert!(h.state().dialog.is_none(), "Ctrl+Shift+E no longer exports");
    press(&mut h, CTRL_ALT_SHIFT, Key::W);
    assert!(matches!(h.state().dialog, Some(Dialog::Export(_))));
}
