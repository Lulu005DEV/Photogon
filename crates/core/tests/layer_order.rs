//! Arranging several layers, showing one alone, and clipping (0.3 Phase 5).

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::{Document, Layer, LayerId};

/// A Background with layers "A" to "D" above it, bottom first.
fn stack() -> (Document, [LayerId; 5]) {
    let mut doc = Document::new(64, 64, Some(WHITE));
    doc.make_bottom_background();
    let paper = doc.active.unwrap();
    let ids = ["A", "B", "C", "D"].map(|name| {
        let layer = Layer::raster(doc.allocate_id(), name);
        doc.insert_top(layer)
    });
    (doc, [paper, ids[0], ids[1], ids[2], ids[3]])
}

#[test]
fn several_layers_move_together_and_keep_their_order() {
    let (mut doc, [paper, a, b, c, d]) = stack();
    assert!(doc.move_layers(&[a, c], None, 5));
    assert_eq!(doc.root(), [paper, b, d, a, c]);
    // The gap can lie between the moved layers themselves.
    assert!(!doc.move_layers(&[a, c], None, 4));
    assert!(
        doc.move_layers(&[c, a], None, 0),
        "not below the Background"
    );
    assert_eq!(doc.root(), [paper, a, c, b, d]);
}

#[test]
fn front_back_and_reverse() {
    let (mut doc, [paper, a, b, c, d]) = stack();
    assert!(doc.to_end(&[a, b], true));
    assert_eq!(doc.root(), [paper, c, d, a, b]);
    assert!(doc.to_end(&[b], false));
    assert_eq!(doc.root(), [paper, b, c, d, a]);
    assert!(doc.reverse_layers(&[b, d, a]));
    assert_eq!(doc.root(), [paper, a, c, d, b], "C keeps its place");
    assert!(!doc.reverse_layers(&[c]));
    assert!(!doc.reverse_layers(&[paper, c]));
}

#[test]
fn bringing_forward_steps_out_of_a_group() {
    let (mut doc, [paper, a, b, c, d]) = stack();
    let group = doc.group_layers(&[b, c]).unwrap();
    assert!(doc.raise(b, true));
    assert_eq!(doc.siblings(Some(group)), [c, b]);
    assert!(doc.raise(b, true));
    assert_eq!(doc.root(), [paper, a, group, b, d]);
    assert!(doc.raise(c, false));
    assert_eq!(doc.root(), [paper, a, c, group, b, d]);
    assert!(!doc.raise(d, true));
}

#[test]
fn show_only_keeps_the_way_to_the_layer_and_can_be_put_back() {
    let (mut doc, [paper, a, b, c, d]) = stack();
    let group = doc.group_layers(&[b, c]).unwrap();
    doc.layer_mut(a).unwrap().props.visible = false;
    let before = doc.show_only(b);
    let shown: Vec<LayerId> = [paper, a, group, b, c, d]
        .into_iter()
        .filter(|&id| doc.is_shown(id))
        .collect();
    assert_eq!(shown, [group, b]);
    doc.restore_visibility(&before);
    assert!(!doc.is_shown(a));
    assert!([paper, group, b, c, d].iter().all(|&id| doc.is_shown(id)));
}

#[test]
fn releasing_a_clipped_layer_releases_those_above_it() {
    let (mut doc, [paper, a, b, c, d]) = stack();
    let clipped = |doc: &Document, id| doc.layer(id).unwrap().props.clipped;
    assert!(!doc.toggle_clip(paper));
    for id in [b, c, d] {
        assert!(doc.toggle_clip(id));
    }
    assert!(doc.toggle_clip(c));
    assert_eq!(
        [a, b, c, d].map(|id| clipped(&doc, id)),
        [false, true, false, false]
    );
}
