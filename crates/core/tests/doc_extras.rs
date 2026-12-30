//! Layer comps, defined patterns and the shared light: editing, undo and the
//! project file.

#![allow(clippy::unwrap_used)]

use photogon_core::history::History;
use photogon_core::io::project;
use photogon_core::{Document, IRect, Layer, LayerId};

fn two_layers() -> (Document, LayerId, LayerId) {
    let mut doc = Document::new(40, 40, Some([255; 4]));
    let mut a = Layer::raster(doc.allocate_id(), "A");
    a.write_canvas8(IRect::new(0, 0, 4, 4), &[[255, 0, 0, 255]; 16]);
    let a = doc.insert_top(a);
    let mut b = Layer::raster(doc.allocate_id(), "B");
    b.write_canvas8(IRect::new(8, 8, 4, 4), &[[0, 0, 255, 255]; 16]);
    let b = doc.insert_top(b);
    (doc, a, b)
}

#[test]
fn a_comp_brings_back_visibility_position_and_appearance() {
    let (mut doc, a, b) = two_layers();
    let comp = doc.add_comp("First", [true, true, true]);
    doc.layer_mut(a).unwrap().props.visible = false;
    doc.layer_mut(b).unwrap().props.offset = (5, 5);
    doc.layer_mut(b).unwrap().props.opacity = 0.25;
    assert!(doc.apply_comp(comp));
    assert!(doc.layer(a).unwrap().props.visible);
    assert_eq!(doc.layer(b).unwrap().props.offset, (0, 0));
    assert_eq!(doc.layer(b).unwrap().props.opacity, 1.0);
}

#[test]
fn a_comp_only_touches_the_parts_it_saved() {
    let (mut doc, a, b) = two_layers();
    let comp = doc.add_comp("Visibility only", [true, false, false]);
    doc.layer_mut(a).unwrap().props.visible = false;
    doc.layer_mut(b).unwrap().props.offset = (5, 5);
    doc.layer_mut(b).unwrap().props.opacity = 0.25;
    doc.apply_comp(comp);
    assert!(doc.layer(a).unwrap().props.visible);
    assert_eq!(doc.layer(b).unwrap().props.offset, (5, 5));
    assert_eq!(doc.layer(b).unwrap().props.opacity, 0.25);
}

#[test]
fn update_delete_and_unknown_ids() {
    let (mut doc, a, _) = two_layers();
    let comp = doc.add_comp("One", [true; 3]);
    doc.layer_mut(a).unwrap().props.visible = false;
    assert!(doc.update_comp(comp));
    doc.layer_mut(a).unwrap().props.visible = true;
    doc.apply_comp(comp);
    assert!(!doc.layer(a).unwrap().props.visible, "the update was saved");
    assert!(doc.remove_comp(comp));
    assert!(!doc.apply_comp(comp) && !doc.remove_comp(comp) && !doc.update_comp(comp));
}

#[test]
fn comps_patterns_and_light_undo_and_redo() {
    let (mut doc, _, _) = two_layers();
    let mut history = History::default();
    let before = doc.clone();
    doc.add_comp("Saved", [true; 3]);
    let pattern = doc.define_pattern("Dot", 2, 2, vec![[1, 2, 3, 255]; 4]);
    doc.extras.light.angle = 45.0;
    assert!(pattern.is_some());
    assert!(history.commit("Extras", &before, &doc));
    history.undo(&mut doc);
    assert!(doc.extras.comps.is_empty() && doc.extras.patterns.is_empty());
    assert_eq!(doc.extras.light.angle, 120.0);
    history.redo(&mut doc);
    assert_eq!(doc.extras.comps.len(), 1);
    assert_eq!(doc.extras.patterns.len(), 1);
    assert_eq!(doc.extras.light.angle, 45.0);
}

#[test]
fn the_project_file_keeps_them() {
    let (mut doc, a, _) = two_layers();
    let comp = doc.add_comp("Saved", [true, false, true]);
    doc.layer_mut(a).unwrap().props.visible = false;
    doc.update_comp(comp);
    let id = doc
        .define_pattern("Pair", 2, 1, vec![[9, 8, 7, 255], [1, 1, 1, 128]])
        .unwrap();
    doc.extras.light.angle = -30.0;
    doc.extras.light.altitude = 55.0;
    let back = project::from_bytes(&project::to_bytes(&doc).unwrap())
        .unwrap()
        .doc;
    assert_eq!(back.extras, doc.extras);
    assert_eq!(back.extras.patterns[0].id, id);
    // New ids carry on after the old ones.
    let mut back = back;
    assert_eq!(
        back.define_pattern("Next", 1, 1, vec![[0; 4]]),
        Some(id + 1)
    );
}

#[test]
fn a_bad_pattern_is_refused() {
    let (mut doc, _, _) = two_layers();
    assert!(doc.define_pattern("Zero", 0, 3, vec![]).is_none());
    assert!(doc.define_pattern("Short", 2, 2, vec![[0; 4]; 3]).is_none());
    assert!(doc.extras.patterns.is_empty());
}
