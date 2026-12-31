//! The Patch tool and Content-Aware Move (core functions).

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::paint::{PatchMode, content_move, patch};
use photogon_core::tile::Plane;
use photogon_core::{Document, LayerId};

fn picture(w: i32, h: i32, colour: impl Fn(i32, i32) -> [u8; 4]) -> (Document, LayerId) {
    let mut doc = Document::new(w as u32, h as u32, Some(WHITE));
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..h {
        for x in 0..w {
            layer.pixels.set8(x, y, colour(x, y));
        }
    }
    (doc, id)
}

fn block(x0: i32, y0: i32, x1: i32, y1: i32) -> Plane<u8> {
    let mut plane = Plane::new(0u8);
    for y in y0..y1 {
        for x in x0..x1 {
            plane.set(x, y, 255);
        }
    }
    plane
}

fn at(doc: &Document, id: LayerId, x: i32, y: i32) -> [u8; 4] {
    doc.layer(id).unwrap().pixels.get8(x, y)
}

fn stripes(x: i32, _y: i32) -> [u8; 4] {
    if (x / 4) % 2 == 0 {
        [220, 40, 40, 255]
    } else {
        [30, 30, 160, 255]
    }
}

fn near(a: [u8; 4], b: [u8; 4], tolerance: i32) -> bool {
    (0..3).all(|k| (i32::from(a[k]) - i32::from(b[k])).abs() <= tolerance)
}

#[test]
fn source_patch_mends_a_blemish_with_texture_from_the_drag() {
    let (mut doc, id) = picture(96, 48, stripes);
    for y in 18..30 {
        for x in 40..52 {
            doc.layer_mut(id).unwrap().pixels.set8(x, y, [0, 0, 0, 255]);
        }
    }
    let area = block(40, 18, 52, 30);
    // Sixteen pixels is two stripe periods, so the texture lines up.
    assert!(patch(&mut doc, id, &area, (16, 0), PatchMode::Source, 1.0));
    for (x, y) in [(41, 19), (45, 24), (50, 28)] {
        assert!(
            near(at(&doc, id, x, y), stripes(x, y), 12),
            "({x},{y}) is {:?}",
            at(&doc, id, x, y)
        );
    }
}

#[test]
fn source_patch_leaves_everything_outside_the_area() {
    let (mut doc, id) = picture(96, 48, stripes);
    let area = block(40, 18, 52, 30);
    assert!(patch(&mut doc, id, &area, (16, 0), PatchMode::Source, 1.0));
    assert_eq!(at(&doc, id, 10, 10), stripes(10, 10));
    assert_eq!(at(&doc, id, 70, 40), stripes(70, 40));
}

#[test]
fn destination_patch_copies_the_content_and_keeps_the_original() {
    let (mut doc, id) = picture(80, 40, |_, _| [200, 200, 200, 255]);
    for y in 10..20 {
        for x in 10..20 {
            doc.layer_mut(id)
                .unwrap()
                .pixels
                .set8(x, y, [20, 160, 40, 255]);
        }
    }
    let area = block(10, 10, 20, 20);
    assert!(patch(
        &mut doc,
        id,
        &area,
        (40, 0),
        PatchMode::Destination,
        1.0
    ));
    assert!(near(at(&doc, id, 55, 15), [20, 160, 40, 255], 10));
    assert_eq!(at(&doc, id, 15, 15), [20, 160, 40, 255]);
    assert!(near(at(&doc, id, 35, 15), [200, 200, 200, 255], 4));
}

#[test]
fn patch_does_not_weight_the_area_twice_by_the_selection() {
    let (mut doc, id) = picture(96, 48, stripes);
    let area = block(40, 18, 52, 30);
    for y in 18..30 {
        for x in 40..52 {
            doc.layer_mut(id).unwrap().pixels.set8(x, y, [0, 0, 0, 255]);
        }
    }
    // A selection that is half strength must not halve the patch.
    let mut half = Plane::new(0u8);
    for y in 18..30 {
        for x in 40..52 {
            half.set(x, y, 128);
        }
    }
    doc.selection = Some(half.clone());
    assert!(patch(&mut doc, id, &area, (16, 0), PatchMode::Source, 1.0));
    assert!(near(at(&doc, id, 45, 24), stripes(45, 24), 12));
    assert!(doc.selection.as_ref().unwrap().same_as(&half));
}

#[test]
fn patch_with_no_drag_or_a_locked_layer_does_nothing() {
    let (mut doc, id) = picture(40, 40, stripes);
    let area = block(10, 10, 20, 20);
    assert!(!patch(&mut doc, id, &area, (0, 0), PatchMode::Source, 1.0));
    doc.layer_mut(id).unwrap().props.locks.pixels = true;
    assert!(!patch(&mut doc, id, &area, (8, 0), PatchMode::Source, 1.0));
    assert!(!content_move(&mut doc, id, &area, (8, 0), false));
}

fn red_square_on_grey() -> (Document, LayerId) {
    let (mut doc, id) = picture(100, 50, |_, _| [150, 150, 150, 255]);
    for y in 18..30 {
        for x in 14..26 {
            doc.layer_mut(id)
                .unwrap()
                .pixels
                .set8(x, y, [230, 30, 30, 255]);
        }
    }
    (doc, id)
}

#[test]
fn content_move_carries_the_object_and_fills_where_it_was() {
    let (mut doc, id) = red_square_on_grey();
    let area = block(14, 18, 26, 30);
    assert!(content_move(&mut doc, id, &area, (50, 0), false));
    assert!(near(at(&doc, id, 69, 23), [230, 30, 30, 255], 12));
    assert!(near(at(&doc, id, 19, 23), [150, 150, 150, 255], 12));
}

#[test]
fn content_extend_copies_the_object_and_keeps_it() {
    let (mut doc, id) = red_square_on_grey();
    let area = block(14, 18, 26, 30);
    assert!(content_move(&mut doc, id, &area, (50, 0), true));
    assert!(near(at(&doc, id, 69, 23), [230, 30, 30, 255], 12));
    assert_eq!(at(&doc, id, 19, 23), [230, 30, 30, 255]);
}

#[test]
fn a_moved_thing_keeps_its_color_and_what_came_along_takes_the_new_one() {
    // A blue disc on light ground, moved loosely cut onto dark ground.
    let disc = |x: i32, y: i32| (x - 40).pow(2) + (y - 50).pow(2) < 15 * 15;
    let mut doc = Document::new(200, 100, Some([255; 4]));
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..100 {
        for x in 0..200 {
            let ground = if x < 90 {
                [210, 200, 190, 255]
            } else {
                [120, 60, 50, 255]
            };
            let color = if disc(x, y) {
                [40, 80, 200, 255]
            } else {
                ground
            };
            layer.pixels.set8(x, y, color);
        }
    }
    let mut area = Plane::new(0u8);
    for y in 25..75 {
        for x in 15..65 {
            area.set(x, y, 255);
        }
    }
    assert!(content_move(&mut doc, id, &area, (105, 0), false));
    let at = |x: i32, y: i32| doc.layer(id).unwrap().pixels.get8(x, y);
    let near = |a: [u8; 4], b: [u8; 3], by: u8| (0..3).all(|k| a[k].abs_diff(b[k]) <= by);
    assert!(near(at(145, 50), [40, 80, 200], 6), "{:?}", at(145, 50));
    assert!(near(at(123, 30), [120, 60, 50], 12), "{:?}", at(123, 30));
    assert!(near(at(40, 50), [210, 200, 190], 6), "{:?}", at(40, 50));
}
