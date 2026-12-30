//! Channels in the interface: the panel, the commands, Apply Image and
//! Calculations.

#![allow(clippy::unwrap_used)]

mod common;

use common::{pixel, run_command, settle, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon_core::doc::ChannelKind;
use photogon_core::mode::{ModeRequest, PaletteKind};
use photogon_core::select;

fn count(h: &common::App) -> usize {
    h.state().tab().unwrap().main_doc().channels().len()
}

fn undo(h: &mut common::App) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(h);
}

fn click_ok(h: &mut common::App) {
    h.step();
    h.get_by_label("OK").click();
    settle(h);
}

fn open_panel(h: &mut common::App) {
    common::only_panel(h, photogon::workspace::layout::PanelId::Channels);
}

fn with_selection() -> common::App {
    let mut h = with_document(60, 40);
    h.state_mut()
        .tab_mut()
        .unwrap()
        .edit("Select", select::select_all);
    h
}

#[test]
fn the_panel_lists_the_composite_and_the_channels_of_the_mode() {
    let mut h = with_document(40, 40);
    open_panel(&mut h);
    for label in ["RGB composite", "Red", "Green", "Blue"] {
        h.get_by_label(label);
    }
    run_command(&mut h, Command::ModeGray);
    h.step();
    h.get_by_label("Gray composite");
    assert!(h.query_by_label("Red").is_none());
}

#[test]
fn clicking_a_plate_shows_it_and_the_composite_brings_the_picture_back() {
    let mut h = with_document(40, 40);
    open_panel(&mut h);
    h.get_by_label("Green").click();
    h.step();
    assert!(h.state().tab().unwrap().proof.plate.is_some());
    h.get_by_label("RGB composite").click();
    h.step();
    assert!(h.state().tab().unwrap().proof.plate.is_none());
}

#[test]
fn save_selection_makes_a_channel_that_undo_removes() {
    let mut h = with_selection();
    open_panel(&mut h);
    run_command(&mut h, Command::SaveSelection);
    h.step();
    assert!(matches!(h.state().dialog, Some(Dialog::Selection(_))));
    click_ok(&mut h);
    assert_eq!(count(&h), 1);
    h.step();
    h.get_by_label("Alpha 1");
    undo(&mut h);
    assert_eq!(count(&h), 0);
}

#[test]
fn save_selection_needs_a_selection() {
    let h = with_document(40, 40);
    assert!(!Command::SaveSelection.enabled(h.state()));
    assert!(!Command::LoadSelection.enabled(h.state()));
}

#[test]
fn load_selection_turns_a_channel_into_a_selection() {
    let mut h = with_selection();
    run_command(&mut h, Command::SaveSelection);
    click_ok(&mut h);
    run_command(&mut h, Command::Deselect);
    assert!(h.state().tab().unwrap().doc.selection.is_none());
    run_command(&mut h, Command::LoadSelection);
    click_ok(&mut h);
    assert!(h.state().tab().unwrap().doc.selection.is_some());
}

#[test]
fn a_spot_channel_keeps_its_ink_and_can_be_edited_and_removed() {
    let mut h = with_document(40, 40);
    run_command(&mut h, Command::ChannelNewSpot);
    click_ok(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert!(matches!(doc.channels()[0].kind, ChannelKind::Spot { .. }));
    assert!(doc.channels()[0].visible);
    run_command(&mut h, Command::ChannelOptions);
    assert!(matches!(h.state().dialog, Some(Dialog::Channel(_))));
    click_ok(&mut h);
    run_command(&mut h, Command::ChannelDelete);
    assert_eq!(count(&h), 0);
    undo(&mut h);
    assert_eq!(count(&h), 1);
}

#[test]
fn channel_commands_wait_for_a_channel_to_be_chosen() {
    let mut h = with_document(40, 40);
    for c in [
        Command::ChannelOptions,
        Command::ChannelDuplicate,
        Command::ChannelDelete,
        Command::ChannelInvert,
    ] {
        assert!(!c.enabled(h.state()), "{c:?}");
    }
    run_command(&mut h, Command::ChannelNew);
    assert_eq!(count(&h), 1);
    run_command(&mut h, Command::ChannelDuplicate);
    click_ok(&mut h);
    assert_eq!(count(&h), 2);
    run_command(&mut h, Command::ChannelInvert);
    let doc = h.state().tab().unwrap().main_doc();
    assert_eq!(doc.channels()[1].plane.get(3, 3), 255);
    assert_eq!(doc.channels()[0].plane.get(3, 3), 0);
}

#[test]
fn apply_image_blends_the_picture_into_the_layer() {
    let mut h = with_document(40, 40);
    run_command(&mut h, Command::ApplyImage);
    h.step();
    assert!(matches!(h.state().dialog, Some(Dialog::Apply(_))));
    h.get_by_label("Invert").click();
    click_ok(&mut h);
    assert_eq!(pixel(&h, 10, 10), [0, 0, 0, 255]);
    undo(&mut h);
    assert_eq!(pixel(&h, 10, 10), [255, 255, 255, 255]);
}

#[test]
fn calculations_make_a_new_channel() {
    let mut h = with_document(40, 40);
    run_command(&mut h, Command::Calculations);
    h.step();
    assert!(matches!(h.state().dialog, Some(Dialog::Calc(_))));
    click_ok(&mut h);
    assert_eq!(count(&h), 1);
    // Multiply of white with white is white.
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.channels()[0].plane.get(5, 5), 255);
}

#[test]
fn apply_image_is_unavailable_in_indexed_colour_but_calculations_are_not() {
    let mut h = with_document(40, 40);
    h.state_mut().tab_mut().unwrap().edit("Index", |doc| {
        doc.convert_mode(&ModeRequest::Indexed {
            colors: 8,
            kind: PaletteKind::Uniform,
            dither: false,
        })
        .unwrap();
    });
    assert!(!Command::ApplyImage.enabled(h.state()));
    assert!(Command::Calculations.enabled(h.state()));
}
