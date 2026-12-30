//! Selection shapes, combining, modifying and clipboard behaviour.

#![allow(clippy::unwrap_used)]

use photogon_core::paint::fill::FloodSettings;
use photogon_core::select::{self, SelectOp, pixels};
use photogon_core::{Document, IRect};

fn doc() -> Document {
    Document::new(64, 64, Some([255; 4]))
}

fn at(doc: &Document, x: i32, y: i32) -> u8 {
    doc.selection.as_ref().map_or(0, |s| s.get(x, y))
}

fn rect(doc: &mut Document, r: IRect, op: SelectOp) {
    let shape = select::rectangle(r, doc.canvas());
    select::apply(doc, shape, op, 0.0);
}

#[test]
fn shapes_combine() {
    let mut d = doc();
    rect(&mut d, IRect::new(0, 0, 20, 20), SelectOp::Replace);
    rect(&mut d, IRect::new(30, 30, 10, 10), SelectOp::Add);
    assert_eq!(
        (at(&d, 5, 5), at(&d, 35, 35), at(&d, 25, 25)),
        (255, 255, 0)
    );
    rect(&mut d, IRect::new(0, 0, 10, 10), SelectOp::Subtract);
    assert_eq!((at(&d, 5, 5), at(&d, 15, 15)), (0, 255));
    rect(&mut d, IRect::new(10, 10, 25, 25), SelectOp::Intersect);
    assert_eq!(
        (at(&d, 15, 15), at(&d, 32, 32), at(&d, 38, 38)),
        (255, 255, 0)
    );
    rect(&mut d, IRect::new(0, 0, 64, 64), SelectOp::Subtract);
    assert!(d.selection.is_none(), "an empty selection is no selection");
}

#[test]
fn ellipse_and_lasso_cover_their_insides() {
    let mut d = doc();
    let shape = select::ellipse(IRect::new(0, 0, 40, 40), d.canvas(), true);
    select::apply(&mut d, shape, SelectOp::Replace, 0.0);
    assert_eq!((at(&d, 20, 20), at(&d, 1, 1)), (255, 0));
    let triangle = [(0.0, 0.0), (60.0, 0.0), (0.0, 60.0)];
    let shape = select::polygon(&triangle, d.canvas(), true);
    select::apply(&mut d, shape, SelectOp::Replace, 0.0);
    assert_eq!((at(&d, 10, 10), at(&d, 50, 50)), (255, 0));
}

#[test]
fn feather_grow_shrink_and_invert() {
    let mut d = doc();
    rect(&mut d, IRect::new(20, 20, 20, 20), SelectOp::Replace);
    assert!(select::grow(&mut d, 4));
    assert_eq!((at(&d, 17, 30), at(&d, 14, 30)), (255, 0));
    assert!(select::shrink(&mut d, 8));
    assert_eq!((at(&d, 30, 30), at(&d, 22, 30)), (255, 0));
    assert!(select::feather(&mut d, 3.0, false));
    let edge = at(&d, 24, 30);
    assert!(edge > 40 && edge < 215, "soft edge, got {edge}");
    select::invert(&mut d);
    assert_eq!(at(&d, 0, 0), 255);
    assert!(at(&d, 30, 30) < 40);
}

#[test]
fn wand_follows_colour() {
    let mut d = doc();
    let id = d.active.unwrap();
    rect(&mut d, IRect::new(0, 0, 32, 64), SelectOp::Replace);
    assert!(pixels::fill(&mut d, id, [200, 0, 0, 255]));
    select::deselect(&mut d);
    assert!(select::wand(
        &mut d,
        (5, 5),
        FloodSettings::default(),
        SelectOp::Replace,
        0.0
    ));
    assert_eq!(select::bounds(&d), Some(IRect::new(0, 0, 32, 64)));
}

#[test]
fn clear_copy_and_paste_respect_the_selection() {
    let mut d = doc();
    let id = d.active.unwrap();
    rect(&mut d, IRect::new(8, 8, 8, 8), SelectOp::Replace);
    let clip = pixels::copy(&d).unwrap();
    assert_eq!(clip.rect, IRect::new(8, 8, 8, 8));
    assert!(pixels::clear(&mut d, id));
    assert_eq!(d.layer(id).unwrap().pixels.get8(9, 9)[3], 0);
    assert_eq!(d.layer(id).unwrap().pixels.get8(0, 0)[3], 255);
    let pasted = pixels::paste(&mut d, &clip, "Layer");
    assert_eq!(d.active, Some(pasted));
    assert_eq!(d.layer(pasted).unwrap().pixels.get8(9, 9), [255; 4]);
}

#[test]
fn outline_traces_the_edge() {
    let mut d = doc();
    rect(&mut d, IRect::new(4, 4, 10, 6), SelectOp::Replace);
    let edges = select::outline(d.selection.as_ref().unwrap());
    assert_eq!(edges.len(), 4);
}
