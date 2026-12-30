//! Placed pictures as smart objects, linked to their file or not.

#![allow(clippy::unwrap_used)]

use photogon_core::composite::flatten;
use photogon_core::doc::{Link, LinkState};
use photogon_core::io::{self, ExportFormat};
use photogon_core::{Document, LayerKind};
use std::path::{Path, PathBuf};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("photogon-link-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn write(path: &Path, w: u32, h: u32, color: [u8; 4]) -> Document {
    let doc = Document::new(w, h, Some(color));
    io::export(&doc, path, ExportFormat::Png).unwrap();
    doc
}

fn at(doc: &Document, x: u32, y: u32) -> [u8; 4] {
    flatten(doc)[(y * doc.width + x) as usize]
}

#[test]
fn a_linked_file_is_read_again_and_the_link_is_saved() {
    let path = temp("hat.png");
    let picture = write(&path, 200, 100, [255, 0, 0, 255]);
    let mut doc = Document::new(640, 480, Some([255; 4]));
    let id = doc.place_smart(&picture, "hat");
    let source = doc.source_of(id).unwrap().id;
    assert!(doc.set_link(source, Link::to(&path)));
    assert_eq!(at(&doc, 320, 240), [255, 0, 0, 255]);
    assert!(doc.links(LinkState::Changed).is_empty());

    let project = temp("scene.photogon");
    io::save(&doc, &project).unwrap();
    let mut back = io::open(&project).unwrap().doc;
    assert_eq!(back.links(LinkState::Same).len(), 1);

    // A smaller picture in its place keeps the middle.
    let new = write(&path, 100, 60, [0, 0, 255, 255]);
    assert_eq!(back.links(LinkState::Changed), [(source, path.clone())]);
    assert!(back.replace_source(source, &new, "hat"));
    back.set_link(source, Link::to(&path));
    assert_eq!(at(&back, 320, 240), [0, 0, 255, 255]);
    assert_eq!(at(&back, 240, 240), [255; 4], "outside the smaller one");
    let bounds = back.layer(id).unwrap().pixel_bounds();
    assert_eq!(
        (bounds.x, bounds.y, bounds.w, bounds.h),
        (270, 210, 100, 60)
    );

    std::fs::remove_file(&path).unwrap();
    assert_eq!(back.links(LinkState::Missing).len(), 1);
    assert_eq!(at(&back, 320, 240), [0, 0, 255, 255], "the copy stays");
}

#[test]
fn a_large_picture_is_scaled_down_and_keeps_its_original() {
    let mut picture = Document::new(1600, 800, Some([0, 200, 0, 255]));
    picture.info.icc = None;
    let mut doc = Document::new(640, 480, Some([255; 4]));
    let id = doc.place_smart(&picture, "wide");
    let LayerKind::Smart(spec) = &doc.layer(id).unwrap().props.kind else {
        unreachable!("a smart object");
    };
    assert!((spec.transform[0] - 0.4).abs() < 1e-9);
    let source = doc.source_of(id).unwrap();
    assert_eq!((source.w, source.h), (1600, 800));
    let b = doc.layer(id).unwrap().pixel_bounds();
    assert_eq!((b.x, b.y, b.w, b.h), (0, 80, 640, 320));
}
