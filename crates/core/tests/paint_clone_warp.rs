//! Scaled, turned and mirrored copies for the Clone Stamp and Healing Brush.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::paint::{CloneSource, Warp};
use photogon_core::{Document, IRect};

/// A grey ramp: 2 per pixel along x, or along y if `down`.
fn ramp(down: bool) -> Document {
    let mut doc = Document::new(100, 100, Some(WHITE));
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..100i32 {
        for x in 0..100i32 {
            let v = ((if down { y } else { x }) * 2) as u8;
            layer.pixels.set8(x, y, [v, v, v, 255]);
        }
    }
    doc
}

/// The grey of canvas pixel `(x, y)` read through the source.
fn grey(source: &CloneSource, x: i32, y: i32) -> f32 {
    source.look(IRect::new(x, y, 1, 1))[0][0] * 255.0
}

fn source(doc: &Document, warp: Warp) -> CloneSource {
    let id = doc.active.unwrap();
    CloneSource::layer(doc, id, (0, 0)).unwrap().warped(warp)
}

fn warp(scale: f32, angle_degrees: f32, flip: bool) -> Warp {
    Warp {
        anchor: (50.0, 50.0),
        scale,
        angle: angle_degrees.to_radians(),
        flip,
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 4.0
}

#[test]
fn a_plain_warp_reads_exactly_like_no_warp() {
    let doc = ramp(false);
    let plain = source(&doc, warp(1.0, 0.0, false));
    let id = doc.active.unwrap();
    let none = CloneSource::layer(&doc, id, (0, 0)).unwrap();
    let rect = IRect::new(10, 10, 30, 30);
    assert_eq!(plain.look(rect), none.look(rect));
}

#[test]
fn twice_the_size_takes_half_the_distance_from_the_anchor() {
    let doc = ramp(false);
    let big = source(&doc, warp(2.0, 0.0, false));
    // Ten pixels right of the anchor shows what is five pixels right of it.
    assert!(close(grey(&big, 60, 50), 110.0), "{}", grey(&big, 60, 50));
    assert!(close(grey(&big, 50, 50), 100.0));
}

#[test]
fn a_quarter_turn_clockwise_carries_up_to_the_right() {
    let doc = ramp(true);
    let turned = source(&doc, warp(1.0, 90.0, false));
    // What is above the anchor now sits to its right.
    assert!(
        close(grey(&turned, 60, 50), 80.0),
        "{}",
        grey(&turned, 60, 50)
    );
    assert!(close(grey(&turned, 40, 50), 120.0));
    // Along y nothing changes any more.
    assert!(close(grey(&turned, 50, 60), 100.0));
}

#[test]
fn mirroring_swaps_left_and_right_of_the_anchor() {
    let doc = ramp(false);
    let mirrored = source(&doc, warp(1.0, 0.0, true));
    assert!(close(grey(&mirrored, 60, 50), 80.0));
    assert!(close(grey(&mirrored, 40, 50), 120.0));
}

#[test]
fn the_offset_moves_the_whole_copy_and_transparency_stays_clear() {
    let mut doc = ramp(false);
    let id = doc.active.unwrap();
    let moved = CloneSource::layer(&doc, id, (10, 0))
        .unwrap()
        .warped(warp(2.0, 0.0, false));
    // The anchor now copies from ten pixels to its right.
    assert!(close(grey(&moved, 50, 50), 120.0));
    // Past the layer's edge there is nothing to copy.
    doc.layer_mut(id).unwrap().pixels.set8(5, 5, [9, 9, 9, 0]);
    let far = CloneSource::layer(&doc, id, (300, 0))
        .unwrap()
        .warped(warp(1.5, 20.0, false));
    assert_eq!(far.look(IRect::new(10, 10, 4, 4))[0][3], 0.0);
}
