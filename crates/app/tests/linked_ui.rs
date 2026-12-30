//! 0.3 Phase 9: Place Linked and what can be done with a linked smart object.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, FixedPicker, pixel, run_command, settle, temp_path, with_document};
use egui::Key;
use photogon::commands::Command as C;
use photogon_core::Document;
use photogon_core::io::{self, ExportFormat};
use std::path::Path;

const RED: [u8; 4] = [230, 20, 20, 255];
const BLUE: [u8; 4] = [20, 20, 230, 255];

fn write(path: &Path, color: [u8; 4], w: u32) {
    let doc = Document::new(w, 100, Some(color));
    io::export(&doc, path, ExportFormat::Png).unwrap();
}

fn placed(name: &str) -> (App, std::path::PathBuf) {
    let path = temp_path(name);
    write(&path, RED, 200);
    let mut h = with_document(600, 400);
    h.state_mut().picker = Box::new(FixedPicker(path.clone()));
    run_command(&mut h, C::PlaceLinked);
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    (h, path)
}

#[test]
fn a_changed_file_is_read_again_on_request() {
    let (mut h, path) = placed("linked-a.png");
    assert_eq!(pixel(&h, 300, 200), RED);
    run_command(&mut h, C::UpdateLinked);
    settle(&mut h);
    assert!(h.state().status.contains("as it was"));
    write(&path, BLUE, 210);
    run_command(&mut h, C::UpdateLinked);
    settle(&mut h);
    assert_eq!(pixel(&h, 300, 200), BLUE);
    run_command(&mut h, C::Undo);
    settle(&mut h);
    assert_eq!(pixel(&h, 300, 200), RED);
}

#[test]
fn an_embedded_one_no_longer_follows_its_file() {
    let (mut h, path) = placed("linked-b.png");
    assert!(C::EmbedLinked.enabled(h.state()));
    run_command(&mut h, C::EmbedLinked);
    write(&path, BLUE, 220);
    assert!(!C::UpdateLinked.enabled(h.state()));
    assert!(!C::EmbedLinked.enabled(h.state()));
    assert_eq!(pixel(&h, 300, 200), RED);
}

#[test]
fn replace_contents_puts_another_picture_in() {
    let (mut h, _) = placed("linked-c.png");
    let other = temp_path("linked-d.png");
    write(&other, BLUE, 100);
    h.state_mut().picker = Box::new(FixedPicker(other.clone()));
    run_command(&mut h, C::ReplaceContents);
    settle(&mut h);
    assert_eq!(pixel(&h, 300, 200), BLUE);
    let doc = &h.state().tab().unwrap().doc;
    let source = doc.source_of(doc.active.unwrap()).unwrap();
    assert_eq!(source.link.as_ref().unwrap().path, other);
}
