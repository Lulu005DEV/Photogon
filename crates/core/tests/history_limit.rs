//! The adjustable undo limit.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::history::History;
use photogon_core::{Document, Layer};

fn step(doc: &mut Document, history: &mut History, x: i32) {
    let before = doc.clone();
    doc.active_layer_mut()
        .unwrap()
        .pixels
        .set8(x, 0, [9, 9, 9, 255]);
    assert!(history.commit("Paint", &before, doc));
}

#[test]
fn lowering_the_limit_drops_the_oldest_steps() {
    let mut doc = Document::new(64, 64, Some(WHITE));
    let mut history = History::with_limit(50);
    for x in 0..10 {
        step(&mut doc, &mut history, x);
    }
    let latest = history.state();
    history.set_limit(4);
    assert_eq!(history.limit(), 4);
    assert_eq!(history.applied(), 4);
    assert_eq!(
        history.state(),
        latest,
        "the current state is still the same state"
    );
    let mut undone = 0;
    while history.undo(&mut doc) {
        undone += 1;
    }
    assert_eq!(undone, 4);
    // The oldest six edits can no longer be undone, and stay applied.
    assert_eq!(
        doc.active_layer().unwrap().pixels.get8(5, 0),
        [9, 9, 9, 255]
    );
    assert_eq!(doc.active_layer().unwrap().pixels.get8(9, 0), WHITE);
}

#[test]
fn raising_the_limit_keeps_more_from_then_on() {
    let mut doc = Document::new(64, 64, Some(WHITE));
    let mut history = History::with_limit(3);
    history.set_limit(8);
    for x in 0..12 {
        step(&mut doc, &mut history, x);
    }
    assert_eq!(history.applied(), 8);
}

#[test]
fn the_limit_never_drops_below_one() {
    let mut history = History::default();
    history.set_limit(0);
    assert_eq!(history.limit(), 1);
}

#[test]
fn trimming_keeps_redo_steps() {
    let mut doc = Document::new(64, 64, Some(WHITE));
    let mut history = History::with_limit(50);
    for x in 0..6 {
        step(&mut doc, &mut history, x);
    }
    history.undo(&mut doc);
    history.set_limit(3);
    assert!(history.can_redo());
    assert!(history.redo(&mut doc));
}

#[test]
fn restoring_a_document_never_reuses_layer_numbers() {
    let mut doc = Document::new(32, 32, Some(WHITE));
    let saved = doc.clone();
    let id = doc.allocate_id();
    doc.insert_top(Layer::raster(id, "Later"));
    let mut restored = doc.clone();
    restored.restore_from(&saved);
    assert_eq!(restored.layer_count(), saved.layer_count());
    assert_ne!(
        restored.allocate_id(),
        id,
        "the number of the lost layer stays taken"
    );
}
