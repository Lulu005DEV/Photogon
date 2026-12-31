//! Undo, redo and layer operations.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::composite::flatten;
use photogon_core::history::History;
use photogon_core::{Document, Layer};

fn paint(doc: &mut Document, x: i32, y: i32) {
    doc.active_layer_mut()
        .unwrap()
        .pixels
        .set8(x, y, [255, 0, 0, 255]);
}

#[test]
fn undo_stores_only_changed_tiles() {
    let mut doc = Document::new(2000, 2000, Some(WHITE));
    let mut history = History::default();
    let before = doc.clone();
    paint(&mut doc, 10, 10);
    assert!(history.commit("Paint", &before, &doc));
    // One tile before and one after, out of 64 in the layer.
    assert_eq!(history.stored_tiles(), 2);
    assert!(history.undo(&mut doc));
    assert_eq!(doc.active_layer().unwrap().pixels.get8(10, 10), WHITE);
    assert!(history.redo(&mut doc));
    assert_eq!(
        doc.active_layer().unwrap().pixels.get8(10, 10),
        [255, 0, 0, 255]
    );
}

#[test]
fn no_change_records_nothing() {
    let doc = Document::new(10, 10, None);
    let mut history = History::default();
    assert!(!history.commit("Nothing", &doc, &doc.clone()));
    assert!(!history.can_undo());
}

#[test]
fn layer_add_delete_reorder_round_trip() {
    let mut doc = Document::new(64, 64, Some(WHITE));
    let mut history = History::default();
    let start = doc.clone();

    let before = doc.clone();
    let mut layer = Layer::raster(doc.allocate_id(), "Top");
    layer.pixels.set8(1, 1, [0, 0, 255, 255]);
    let top = doc.insert_above_active(layer);
    history.commit("New layer", &before, &doc);
    let added = doc.clone();

    let before = doc.clone();
    assert!(doc.raise(top, false));
    history.commit("Reorder", &before, &doc);
    assert_eq!(doc.root()[0], top);
    assert_eq!(flatten(&doc)[65], WHITE);

    let before = doc.clone();
    assert!(doc.remove(top));
    history.commit("Delete", &before, &doc);
    assert_eq!(doc.layer_count(), 1);

    history.jump(&mut doc, 1);
    assert_eq!(flatten(&doc), flatten(&added));
    assert_eq!(doc.root(), added.root());
    history.jump(&mut doc, 0);
    assert_eq!(doc.root(), start.root());
    assert_eq!(doc.active, start.active);
    history.jump(&mut doc, 3);
    assert_eq!(doc.layer_count(), 1);
}

#[test]
fn state_ids_track_saved_position_and_limit() {
    let mut doc = Document::new(8, 8, None);
    let mut history = History::with_limit(2);
    assert_eq!(history.state(), 0);
    for i in 0..4 {
        let before = doc.clone();
        paint(&mut doc, i, 0);
        history.commit("Paint", &before, &doc);
    }
    assert_eq!(history.applied(), 2);
    let latest = history.state();
    history.undo(&mut doc);
    assert_ne!(history.state(), latest);
    history.redo(&mut doc);
    assert_eq!(history.state(), latest);
}

#[test]
fn writing_the_same_again_makes_no_step() {
    let mut doc = Document::new(600, 300, Some(WHITE));
    let mut history = History::default();
    paint(&mut doc, 10, 10);
    let before = doc.clone();
    paint(&mut doc, 10, 10);
    assert!(!history.commit("Paint", &before, &doc));
    // An empty tile that was written to is still empty.
    let far = doc.active_layer_mut().unwrap();
    far.pixels.set8(5000, 5000, [0, 0, 0, 0]);
    assert!(!history.commit("Paint", &before, &doc));
    paint(&mut doc, 11, 10);
    assert!(history.commit("Paint", &before, &doc));
}
