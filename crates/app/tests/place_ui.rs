//! Place Embedded and Open as Smart Object (0.3 Phase 9).

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, FixedPicker, pixel, run_command, settle, temp_path, with_document};
use photogon::commands::Command;
use photogon_core::Document;
use photogon_core::io::{self, ExportFormat};

fn layers(h: &App) -> usize {
    h.state().tab().unwrap().doc.layer_count()
}

#[test]
fn place_adds_a_centred_layer_from_a_file() {
    let small = Document::new(40, 30, Some([200, 30, 30, 255]));
    let png = temp_path("badge.png");
    io::export(&small, &png, ExportFormat::Png).unwrap();

    let mut h = with_document(100, 80);
    h.state_mut().picker = Box::new(FixedPicker(png));
    run_command(&mut h, Command::PlaceFile);
    settle(&mut h);
    assert_eq!(layers(&h), 2);
    assert!(h.state().transform.is_some(), "the box is around it");
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(h.state().transform.is_none());
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.active_layer().unwrap().props.name, "badge");
    assert!(doc.is_smart(doc.active.unwrap()));
    assert_eq!(pixel(&h, 50, 40), [200, 30, 30, 255], "center is covered");
    assert_eq!(pixel(&h, 5, 5), [255, 255, 255, 255], "the corner is not");
}

#[test]
fn a_large_picture_is_placed_to_fit_and_esc_takes_it_back() {
    let large = Document::new(1200, 600, Some([20, 90, 200, 255]));
    let png = temp_path("large.png");
    io::export(&large, &png, ExportFormat::Png).unwrap();
    let mut h = with_document(600, 400);
    h.state_mut().picker = Box::new(FixedPicker(png));
    run_command(&mut h, Command::PlaceFile);
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    let at = doc.active_layer().unwrap().pixel_bounds();
    assert_eq!((at.x, at.y, at.w, at.h), (0, 50, 600, 300));
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert_eq!(layers(&h), 1);
}

#[test]
fn open_as_smart_object_makes_a_document_around_the_picture() {
    let picture = Document::new(640, 480, Some([20, 90, 200, 255]));
    let png = temp_path("smart.png");
    io::export(&picture, &png, ExportFormat::Png).unwrap();
    let mut h = common::harness();
    h.state_mut().picker = Box::new(FixedPicker(png));
    run_command(&mut h, Command::OpenAsSmart);
    settle(&mut h);
    let tab = h.state().tab().unwrap();
    assert_eq!((tab.doc.width, tab.doc.height), (640, 480));
    assert!(tab.doc.is_smart(tab.doc.active.unwrap()));
    assert!(tab.path.is_none(), "saving must not write over the picture");
}
