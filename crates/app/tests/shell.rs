//! Phase 1: window layout, new/open/save, zoom and pan.

#![allow(clippy::unwrap_used)]

mod common;

use common::{FixedPicker, harness, settle, temp_path, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;

#[test]
fn window_has_menus_panels_and_tools() {
    let mut h = harness();
    h.step();
    for label in ["File", "Edit", "Image", "Layer", "Select", "Filter", "View"] {
        h.get_by_label(label);
    }
    for label in [
        "Layers panel",
        "Properties panel",
        "Color panel",
        "History panel",
    ] {
        h.get_by_label(label);
    }
    h.get_by_label("Hand Tool (H)");
}

#[test]
fn new_document_through_the_dialog() {
    let mut h = harness();
    h.step();
    h.key_press_modifiers(Modifiers::COMMAND, Key::N);
    h.step();
    h.step();
    h.get_by_label("New Document");
    h.get_by_label("Create").click();
    settle(&mut h);
    let tab = h.state().tab().unwrap();
    assert_eq!((tab.doc.width, tab.doc.height), (1920, 1080));
    // 8×5 tiles of 256 cover a 1920×1080 canvas.
    assert_eq!(tab.cache.tile_count(), 40);
}

#[test]
fn zoom_shortcuts_and_hand_pan() {
    let mut h = with_document(4000, 3000);
    let fitted = h.state().tab().unwrap().view.zoom;
    assert!(fitted < 0.25);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num1);
    h.step();
    settle(&mut h);
    assert!((h.state().tab().unwrap().view.zoom - 1.0).abs() < 1e-6);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Equals);
    h.step();
    settle(&mut h);
    assert!(h.state().tab().unwrap().view.zoom > 1.0);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num0);
    h.step();
    h.step();
    assert!((h.state().tab().unwrap().view.zoom - fitted).abs() < 1e-6);

    // A picture that fits stays in the middle, unless Overscroll is on.
    h.state_mut().settings.view.overscroll = true;
    h.key_press(Key::H);
    h.step();
    let before = h.state().tab().unwrap().view.center;
    let middle = h.state().tab().unwrap().view.area.center();
    h.hover_at(middle);
    h.drag_at(middle);
    h.step();
    h.hover_at(middle + egui::vec2(60.0, 40.0));
    h.step();
    h.drop_at(middle + egui::vec2(60.0, 40.0));
    h.step();
    let after = h.state().tab().unwrap().view.center;
    assert!(after.x < before.x && after.y < before.y);
}

#[test]
fn save_then_open_round_trips() {
    let path = temp_path("shell.photogon");
    let mut h = with_document(120, 90);
    h.state_mut().picker = Box::new(FixedPicker(path.clone()));
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    h.step();
    settle(&mut h);
    assert!(path.exists());
    assert_eq!(h.state().tab().unwrap().name, "shell.photogon");
    h.key_press_modifiers(Modifiers::COMMAND, Key::O);
    h.step();
    settle(&mut h);
    assert_eq!(h.state().tabs.len(), 2);
    assert_eq!(h.state().tab().unwrap().doc.width, 120);
    assert!(h.state().dialog.is_none());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn opening_a_missing_file_explains_why() {
    let mut h = harness();
    h.state_mut().picker = Box::new(FixedPicker(temp_path("nope.png")));
    h.key_press_modifiers(Modifiers::COMMAND, Key::O);
    h.step();
    settle(&mut h);
    h.get_by_label("Could not open the file");
    assert!(h.state().tabs.is_empty());
}

#[test]
fn a_psd_that_lost_something_is_not_overwritten_by_save() {
    let doc = photogon_core::Document::new(40, 30, Some([255; 4]));
    let path = temp_path("lossy.psd");
    photogon_core::io::psd::save(&doc, &path).unwrap();
    // The same file said to be a duotone, whose inks are not read.
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[24..26].copy_from_slice(&[0, 8]);
    std::fs::write(&path, bytes).unwrap();

    let mut h = harness();
    h.state_mut().picker = Box::new(FixedPicker(path.clone()));
    h.key_press_modifiers(Modifiers::COMMAND, Key::O);
    h.step();
    settle(&mut h);
    h.get_by_label("Opened with some changes");
    assert_eq!(h.state().tab().unwrap().name, "lossy.psd");
    assert!(h.state().tab().unwrap().path.is_none());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn export_writes_each_format() {
    for (kind, name) in [("PNG", "e.png"), ("JPEG", "e.jpg"), ("WebP", "e.webp")] {
        let path = temp_path(name);
        let mut h = with_document(64, 48);
        h.state_mut().picker = Box::new(FixedPicker(path.clone()));
        h.get_by_label("File").click();
        h.step();
        h.step();
        h.get_by_label_contains("Export").click();
        h.step();
        h.step();
        h.get_by_label_contains("Export As…").click();
        h.step();
        h.step();
        // The file type is a list; PNG is the one that is already chosen.
        h.get_by_label("File type").click();
        h.step();
        h.step();
        h.get_all_by_label(kind).last().unwrap().click();
        // The dialog grows with the quality slider and re-centres.
        h.step();
        h.step();
        h.step();
        h.get_by_label("Export…").click();
        h.step();
        h.step();
        settle(&mut h);

        let back = photogon_core::io::open(&path).unwrap().doc;
        assert_eq!((back.width, back.height), (64, 48), "{kind}");
        std::fs::remove_file(path).unwrap();
    }
}

#[test]
fn enter_accepts_a_dialog_and_escape_cancels_it() {
    let mut h = harness();
    h.step();
    h.key_press_modifiers(Modifiers::COMMAND, Key::N);
    h.step();
    h.step();
    h.key_press(Key::Escape);
    h.step();
    h.step();
    assert!(h.state().dialog.is_none() && h.state().tabs.is_empty());
    h.key_press_modifiers(Modifiers::COMMAND, Key::N);
    h.step();
    h.step();
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(h.state().dialog.is_none());
    assert_eq!(h.state().tabs.len(), 1);
}
