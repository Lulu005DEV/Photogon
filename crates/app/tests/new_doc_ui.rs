//! 0.3 Phase 9: the New Document window.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, pixel, run_command, settle, type_into};
use egui::Role;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::{Dialog, NewDocument, NewFill};
use photogon_core::units::Unit;

fn opened() -> App {
    let mut h = common::harness();
    h.step();
    run_command(&mut h, Command::New);
    h.step();
    h
}

fn dialog(h: &mut App) -> &mut NewDocument {
    match &mut h.state_mut().dialog {
        Some(Dialog::New(d)) => d,
        _ => unreachable!("the window is open"),
    }
}

/// The start screen and the status bar say some of the same words; the window
/// comes last.
fn card<'a>(h: &'a App, name: &'a str) -> egui_kittest::Node<'a> {
    h.get_all_by_label(name).last().unwrap()
}

fn create(h: &mut App) {
    h.get_by_role_and_label(Role::Button, "Create").click();
    settle(h);
}

#[test]
fn the_name_and_a_custom_background_are_used() {
    let mut h = opened();
    assert!(dialog(&mut h).name.starts_with("Untitled-"));
    type_into(&mut h, "Name", "Poster");
    dialog(&mut h).use_size(640.0, 480.0, Unit::Pixels, 72.0);
    (dialog(&mut h).fill, dialog(&mut h).custom) = (NewFill::Custom, [10, 120, 60, 255]);
    create(&mut h);
    assert_eq!(h.state().tab().unwrap().name, "Poster");
    assert_eq!(pixel(&h, 320, 240), [10, 120, 60, 255]);
}

#[test]
fn a_card_sets_the_size_and_the_buttons_turn_it() {
    let mut h = opened();
    h.get_by_role_and_label(Role::Button, "Print").click();
    h.step();
    h.step();
    card(&h, "A4").click();
    h.step();
    assert_eq!(dialog(&mut h).pixels(), (2480, 3508));
    h.get_by_label("Landscape").click();
    h.step();
    assert_eq!(dialog(&mut h).pixels(), (3508, 2480));
    h.get_by_label("Portrait").click();
    h.step();
    assert_eq!(dialog(&mut h).pixels(), (2480, 3508));
}

#[test]
fn sizes_used_before_and_saved_ones_come_back() {
    let mut h = opened();
    dialog(&mut h).use_size(700.0, 450.0, Unit::Pixels, 96.0);
    type_into(&mut h, "Name", "Banner");
    h.get_by_label("Save Preset").click();
    h.step();
    create(&mut h);
    run_command(&mut h, Command::New);
    h.step();
    h.step();
    card(&h, "700 × 450 px");
    h.get_by_label("Saved").click();
    h.step();
    h.step();
    h.get_by_label("Banner").click();
    h.step();
    let d = dialog(&mut h);
    assert_eq!((d.pixels(), d.dpi), ((700, 450), 96.0));
}

#[test]
fn a_picture_on_the_clipboard_gives_its_size() {
    let mut h = common::harness();
    h.state_mut().clipboard_reader =
        || Some(egui::ColorImage::filled([333, 222], egui::Color32::RED));
    run_command(&mut h, Command::New);
    h.step();
    h.step();
    assert_eq!(dialog(&mut h).pixels(), (333, 222));
    h.get_by_label("Clipboard");
}

#[test]
fn artboards_puts_the_page_on_one() {
    let mut h = opened();
    dialog(&mut h).use_size(640.0, 480.0, Unit::Pixels, 72.0);
    h.get_by_label("Artboards").click();
    h.step();
    create(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.artboards().len(), 1);
    assert_eq!((doc.width, doc.height), (640, 480));
}
