//! Smooth, Border, Grow, Similar and Transform Selection.

#![allow(clippy::unwrap_used)]

use kurbo::Affine;
use photogon_core::select::{self, SelectOp};
use photogon_core::{Document, IRect};

fn doc() -> Document {
    Document::new(64, 64, Some([255; 4]))
}

fn at(doc: &Document, x: i32, y: i32) -> u8 {
    doc.selection.as_ref().map_or(0, |s| s.get(x, y))
}

fn select_rect(doc: &mut Document, r: IRect) {
    let shape = select::rectangle(r, doc.canvas());
    select::apply(doc, shape, SelectOp::Replace, 0.0);
}

fn paint(doc: &mut Document, r: IRect, colour: [u8; 4]) {
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    layer.write_canvas8(r, &vec![colour; r.area()]);
}

#[test]
fn smooth_rounds_corners_and_fills_a_notch() {
    let mut d = doc();
    select_rect(&mut d, IRect::new(16, 16, 32, 32));
    // Punch a one-pixel hole and a one-pixel spur.
    let mut sel = d.selection.clone().unwrap();
    sel.set(30, 30, 0);
    sel.set(10, 30, 255);
    d.selection = Some(sel);
    assert!(select::smooth(&mut d, 4));
    assert_eq!(at(&d, 30, 30), 255, "the hole is filled");
    assert_eq!(at(&d, 10, 30), 0, "the spur is gone");
    assert!(at(&d, 16, 16) < 255, "the corner is rounded");
    assert_eq!(at(&d, 32, 32), 255, "the middle stays selected");
}

#[test]
fn border_keeps_a_band_round_the_edge() {
    let mut d = doc();
    select_rect(&mut d, IRect::new(16, 16, 32, 32));
    assert!(select::border(&mut d, 6));
    assert_eq!(at(&d, 32, 32), 0, "the middle is no longer selected");
    assert_eq!(at(&d, 17, 32), 255, "just inside the edge");
    assert_eq!(at(&d, 14, 32), 255, "just outside the edge");
    assert_eq!(at(&d, 5, 32), 0, "far outside");
}

#[test]
fn grow_takes_one_ring_of_similar_pixels_only() {
    let mut d = doc();
    paint(&mut d, IRect::new(20, 20, 10, 10), [255, 0, 0, 255]);
    paint(&mut d, IRect::new(30, 20, 5, 10), [250, 0, 0, 255]);
    select_rect(&mut d, IRect::new(20, 20, 10, 10));
    assert!(select::grow_by_colour(&mut d, 16, false));
    assert_eq!(
        at(&d, 30, 25),
        255,
        "a close red next to the selection joins"
    );
    assert_eq!(at(&d, 31, 25), 0, "only one ring is added per call");
    assert_eq!(at(&d, 19, 25), 0, "white does not join red");
    assert!(select::grow_by_colour(&mut d, 16, false));
    assert_eq!(at(&d, 31, 25), 255);
}

#[test]
fn similar_selects_matching_colours_anywhere() {
    let mut d = doc();
    paint(&mut d, IRect::new(4, 4, 8, 8), [255, 0, 0, 255]);
    paint(&mut d, IRect::new(40, 40, 8, 8), [252, 3, 0, 255]);
    paint(&mut d, IRect::new(40, 4, 8, 8), [0, 0, 255, 255]);
    select_rect(&mut d, IRect::new(4, 4, 8, 8));
    assert!(select::select_similar(&mut d, 16, false));
    assert_eq!(at(&d, 44, 44), 255, "the second red patch");
    assert_eq!(at(&d, 44, 8), 0, "blue is not similar");
    assert_eq!(at(&d, 30, 30), 0, "white is not similar");
}

#[test]
fn transform_selection_scales_rotates_and_moves() {
    let mut d = doc();
    select_rect(&mut d, IRect::new(20, 20, 16, 16));
    let map = select::about_centre(&d, (200.0, 100.0), 0.0, (0.0, 0.0)).unwrap();
    assert!(select::transform_selection(&mut d, map));
    assert_eq!(
        (at(&d, 14, 28), at(&d, 42, 28), at(&d, 28, 18)),
        (255, 255, 0)
    );
    let map = select::about_centre(&d, (100.0, 100.0), 0.0, (10.0, 0.0)).unwrap();
    select::transform_selection(&mut d, map);
    assert_eq!(at(&d, 52, 28), 255, "moved right by ten");
    let turn = Affine::rotate(std::f64::consts::FRAC_PI_2);
    let before = select::bounds(&d).unwrap();
    select::transform_selection(&mut d, turn);
    let after = select::bounds(&d);
    assert!(after.is_none() || after.unwrap() != before);
}

#[test]
fn nothing_selected_means_nothing_to_do() {
    let mut d = doc();
    assert!(!select::smooth(&mut d, 3));
    assert!(!select::border(&mut d, 3));
    assert!(!select::grow_by_colour(&mut d, 10, false));
    assert!(!select::select_similar(&mut d, 10, false));
    assert!(!select::transform_selection(&mut d, Affine::IDENTITY));
}
