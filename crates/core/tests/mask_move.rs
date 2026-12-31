//! Setting a mask from coverage, and moving or copying masks between layers.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::doc::{MaskStart, add_mask, move_mask, set_mask};
use photogon_core::tile::Plane;
use photogon_core::{Document, IRect, Layer, LayerId};

fn two_layers() -> (Document, LayerId, LayerId) {
    let mut doc = Document::new(32, 32, Some(WHITE));
    let a = Layer::raster(doc.allocate_id(), "A");
    let a = doc.insert_top(a);
    let b = Layer::raster(doc.allocate_id(), "B");
    let b = doc.insert_top(b);
    (doc, a, b)
}

fn at(doc: &Document, id: LayerId, x: i32, y: i32) -> u8 {
    doc.layer(id)
        .unwrap()
        .mask_on(None, IRect::new(x, y, 1, 1))
        .unwrap()[0]
}

#[test]
fn set_mask_uses_the_coverage_and_hides_the_rest() {
    let (mut doc, a, _) = two_layers();
    let rect = IRect::new(4, 4, 8, 8);
    assert!(set_mask(&mut doc, a, rect, &[200; 64]));
    assert_eq!((at(&doc, a, 5, 5), at(&doc, a, 20, 20)), (200, 0));
    // The wrong amount of data is refused and changes nothing.
    assert!(!set_mask(&mut doc, a, rect, &[1; 3]));
    assert_eq!(at(&doc, a, 5, 5), 200);
}

#[test]
fn set_mask_follows_a_layer_that_has_moved() {
    let (mut doc, a, _) = two_layers();
    doc.layer_mut(a).unwrap().props.offset = (10, 0);
    assert!(set_mask(&mut doc, a, IRect::new(12, 0, 4, 4), &[255; 16]));
    assert_eq!((at(&doc, a, 13, 1), at(&doc, a, 5, 1)), (255, 0));
}

#[test]
fn moving_a_mask_takes_it_from_the_first_layer() {
    let (mut doc, a, b) = two_layers();
    assert!(add_mask(&mut doc, a, MaskStart::HideAll));
    doc.layer_mut(a).unwrap().props.mask_density = 0.5;
    assert!(move_mask(&mut doc, a, b, false));
    assert!(doc.layer(a).unwrap().mask.is_none());
    let moved = doc.layer(b).unwrap();
    assert!(moved.mask.is_some());
    assert!((moved.props.mask_density - 0.5).abs() < 1e-6);
}

#[test]
fn copying_a_mask_keeps_the_original() {
    let (mut doc, a, b) = two_layers();
    assert!(add_mask(&mut doc, a, MaskStart::RevealAll));
    assert!(move_mask(&mut doc, a, b, true));
    assert!(doc.layer(a).unwrap().mask.is_some() && doc.layer(b).unwrap().mask.is_some());
}

#[test]
fn a_moved_mask_keeps_its_place_on_the_canvas() {
    let (mut doc, a, b) = two_layers();
    doc.layer_mut(a).unwrap().props.offset = (6, 0);
    assert!(add_mask(&mut doc, a, MaskStart::RevealAll));
    let mut plane = Plane::new(0);
    plane.write_rect(IRect::new(0, 0, 4, 4), &[255; 16]);
    doc.layer_mut(a).unwrap().mask = Some(plane);
    assert_eq!((at(&doc, a, 7, 1), at(&doc, a, 1, 1)), (255, 0));
    assert!(move_mask(&mut doc, a, b, false));
    assert_eq!((at(&doc, b, 7, 1), at(&doc, b, 1, 1)), (255, 0));
}

#[test]
fn a_mask_that_is_already_there_is_replaced() {
    let (mut doc, a, b) = two_layers();
    assert!(add_mask(&mut doc, a, MaskStart::HideAll));
    assert!(add_mask(&mut doc, b, MaskStart::RevealAll));
    assert!(move_mask(&mut doc, a, b, true));
    assert_eq!(at(&doc, b, 3, 3), 0);
}

#[test]
fn nothing_moves_without_a_mask_or_onto_itself() {
    let (mut doc, a, b) = two_layers();
    assert!(!move_mask(&mut doc, a, b, false));
    assert!(add_mask(&mut doc, a, MaskStart::RevealAll));
    assert!(!move_mask(&mut doc, a, a, false));
    assert!(doc.layer(a).unwrap().mask.is_some());
}
