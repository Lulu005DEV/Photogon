//! Bit depth: 16-bit and 32-bit storage through the compositor, tools,
//! adjustments, filters, undo and the project file.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use photogon_core::adjust::{self, Adjustment};
use photogon_core::color::{BLACK, WHITE};
use photogon_core::composite::{render, render_display};
use photogon_core::history::History;
use photogon_core::paint::gradient::{Gradient, GradientShape, apply};
use photogon_core::{Depth, Document, IRect};

fn deep(depth: Depth, w: u32, h: u32) -> Document {
    let mut doc = Document::new(w, h, Some(WHITE));
    assert!(doc.set_depth(depth));
    doc
}

fn ramp(doc: &mut Document) {
    let id = doc.active.unwrap();
    let g = Gradient::two(GradientShape::Linear, BLACK, WHITE, 1.0);
    let w = doc.width as f32;
    assert!(apply(doc, id, &g, (0.0, 0.0), (w, 0.0)));
}

fn distinct_reds(doc: &Document) -> usize {
    let layer = doc.active_layer().unwrap();
    let row = layer.read_canvas(IRect::new(0, 2, doc.width as i32, 1));
    row.iter()
        .map(|p| (p[0] * 65535.0).round() as u32)
        .collect::<BTreeSet<_>>()
        .len()
}

#[test]
fn a_16_bit_gradient_has_far_more_levels_than_an_8_bit_one() {
    let mut eight = Document::new(2000, 4, Some(WHITE));
    let mut sixteen = deep(Depth::Sixteen, 2000, 4);
    ramp(&mut eight);
    ramp(&mut sixteen);
    assert!(distinct_reds(&eight) <= 256);
    assert!(
        distinct_reds(&sixteen) > 1500,
        "{}",
        distinct_reds(&sixteen)
    );
}

#[test]
fn changing_depth_converts_every_layer_and_scales_memory() {
    let mut doc = Document::new(300, 300, Some([10, 20, 30, 255]));
    let before = doc.stored_bytes();
    assert!(doc.set_depth(Depth::Sixteen));
    assert_eq!(doc.stored_bytes(), before * 2);
    assert!(doc.set_depth(Depth::Float));
    assert_eq!(doc.stored_bytes(), before * 4);
    assert!(!doc.set_depth(Depth::Float), "already there");
    let look = render_display(&doc, IRect::new(5, 5, 1, 1));
    assert_eq!(look, [[10, 20, 30, 255]]);
}

#[test]
fn undo_and_redo_bring_the_depth_back() {
    let mut doc = Document::new(40, 40, Some([200, 100, 50, 255]));
    let mut history = History::default();
    let before = doc.clone();
    doc.set_depth(Depth::Sixteen);
    assert!(history.commit("Mode", &before, &doc));
    assert!(history.undo(&mut doc));
    assert_eq!(doc.depth, Depth::Eight);
    assert_eq!(doc.active_layer().unwrap().pixels.depth(), Depth::Eight);
    assert!(history.redo(&mut doc));
    assert_eq!(doc.depth, Depth::Sixteen);
    assert_eq!(doc.active_layer().unwrap().pixels.depth(), Depth::Sixteen);
    assert_eq!(
        doc.active_layer().unwrap().pixel8(1, 1),
        [200, 100, 50, 255]
    );
}

#[test]
fn the_compositor_keeps_sixteen_bit_precision_and_hdr_values() {
    let mut doc = deep(Depth::Sixteen, 8, 8);
    let id = doc.active.unwrap();
    let rect = IRect::new(0, 0, 8, 8);
    doc.layer_mut(id)
        .unwrap()
        .write_canvas(rect, &vec![[0.123_456, 0.5, 0.25, 1.0]; 64]);
    let out = render(&doc, rect)[0];
    assert!((out[0] - 0.123_456).abs() < 0.000_02, "{out:?}");
    let mut hdr = deep(Depth::Float, 8, 8);
    let id = hdr.active.unwrap();
    hdr.layer_mut(id)
        .unwrap()
        .write_canvas(rect, &vec![[6.5, 0.0, 0.0, 1.0]; 64]);
    assert_eq!(render(&hdr, rect)[0][0], 6.5);
}

#[test]
fn adjustments_do_not_squeeze_sixteen_bit_pictures_into_256_levels() {
    let mut doc = deep(Depth::Sixteen, 2000, 4);
    ramp(&mut doc);
    let id = doc.active.unwrap();
    let curve = Adjustment::BrightnessContrast {
        brightness: 0,
        contrast: 30,
        legacy: false,
    };
    assert!(adjust::apply_to_layer(&mut doc, id, &curve));
    assert!(distinct_reds(&doc) > 1000, "{}", distinct_reds(&doc));
}

#[test]
fn exposure_in_a_32_bit_picture_goes_beyond_white() {
    let mut doc = deep(Depth::Float, 4, 4);
    let id = doc.active.unwrap();
    let up = Adjustment::Exposure {
        stops: 2.0,
        offset: 0.0,
        gamma: 1.0,
    };
    assert!(adjust::apply_to_layer(&mut doc, id, &up));
    assert!(doc.active_layer().unwrap().pixels.get(1, 1)[0] > 1.5);
}
