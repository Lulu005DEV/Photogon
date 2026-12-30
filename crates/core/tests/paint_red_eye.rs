//! Red Eye: finds red inside the click area and turns it into a dark pupil.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::paint::red_eye;
use photogon_core::{Document, LayerId};

const SKIN: [u8; 4] = [205, 160, 140, 255];
const PUPIL: [u8; 4] = [225, 45, 40, 255];

/// A face with a red pupil of radius 6 at (50, 40), a second red spot at
/// (50, 62) and a white of the eye around the pupil.
fn face() -> (Document, LayerId) {
    let mut doc = Document::new(100, 80, Some(WHITE));
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..80i32 {
        for x in 0..100i32 {
            let to_eye = f64::from(x - 50).hypot(f64::from(y - 40));
            let to_spot = f64::from(x - 50).hypot(f64::from(y - 62));
            let colour = if to_eye <= 6.0 {
                PUPIL
            } else if to_eye <= 7.5 {
                [215, 110, 100, 255]
            } else if to_eye <= 14.0 {
                [235, 230, 225, 255]
            } else if to_spot <= 4.0 {
                [250, 20, 20, 255]
            } else {
                SKIN
            };
            layer.pixels.set8(x, y, colour);
        }
    }
    (doc, id)
}

fn at(doc: &Document, id: LayerId, x: i32, y: i32) -> [u8; 4] {
    doc.layer(id).unwrap().pixels.get8(x, y)
}

fn redness(p: [u8; 4]) -> i32 {
    i32::from(p[0]) - i32::from(p[1].max(p[2]))
}

#[test]
fn the_red_pupil_becomes_a_dark_neutral_one() {
    let (mut doc, id) = face();
    assert!(red_eye(&mut doc, id, (50, 40), 16, 0.5));
    for (x, y) in [(50, 40), (46, 38), (54, 43)] {
        let p = at(&doc, id, x, y);
        assert!(redness(p) < 12, "({x},{y}) is still red: {p:?}");
        assert!(p[0] < 140, "({x},{y}) is not dark: {p:?}");
    }
}

#[test]
fn darker_amount_makes_a_darker_pupil() {
    let (mut gentle, id) = face();
    let (mut strong, _) = face();
    assert!(red_eye(&mut gentle, id, (50, 40), 16, 0.0));
    assert!(red_eye(&mut strong, id, (50, 40), 16, 1.0));
    assert!(at(&strong, id, 50, 40)[0] < at(&gentle, id, 50, 40)[0]);
}

#[test]
fn the_rest_of_the_picture_is_left_alone() {
    let (mut doc, id) = face();
    assert!(red_eye(&mut doc, id, (50, 40), 16, 0.5));
    assert_eq!(
        at(&doc, id, 50, 54),
        [235, 230, 225, 255],
        "white of the eye"
    );
    assert_eq!(at(&doc, id, 5, 5), SKIN);
    assert_eq!(
        at(&doc, id, 50, 62),
        [250, 20, 20, 255],
        "a separate red thing"
    );
}

#[test]
fn clicking_where_nothing_is_red_does_nothing() {
    let (mut doc, id) = face();
    assert!(!red_eye(&mut doc, id, (10, 10), 8, 0.5));
    assert_eq!(at(&doc, id, 50, 40), PUPIL);
}

#[test]
fn a_locked_layer_is_refused_and_the_selection_limits_the_correction() {
    let (mut doc, id) = face();
    doc.layer_mut(id).unwrap().props.locks.pixels = true;
    assert!(!red_eye(&mut doc, id, (50, 40), 16, 0.5));
    doc.layer_mut(id).unwrap().props.locks.pixels = false;
    let mut left = photogon_core::Plane::new(0u8);
    for y in 0..80 {
        for x in 0..50 {
            left.set(x, y, 255);
        }
    }
    doc.selection = Some(left);
    assert!(red_eye(&mut doc, id, (50, 40), 16, 0.5));
    assert!(redness(at(&doc, id, 46, 40)) < 12);
    assert_eq!(at(&doc, id, 54, 40), PUPIL);
}
