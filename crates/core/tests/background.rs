//! The Background layer: what makes one, and what it refuses.

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use image::RgbaImage;
use photogon_core::doc::{MaskStart, add_mask};
use photogon_core::select::{self, Floating, SelectOp, apply, rectangle};
use photogon_core::transform::crop;
use photogon_core::{Document, IRect, Layer, LayerId, io};

const RED: [u8; 4] = [255, 0, 0, 255];

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("photogon-bg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

/// A 600 x 400 picture: a white Background and a red square layer above it.
fn picture() -> (Document, LayerId, LayerId) {
    let mut doc = Document::new(600, 400, Some([255; 4]));
    assert!(doc.make_bottom_background());
    let bg = doc.background().unwrap();
    let mut top = Layer::raster(doc.allocate_id(), "Layer 1");
    top.write_canvas8(IRect::new(300, 100, 50, 50), &[RED; 2500]);
    let top = doc.insert_above_active(top);
    (doc, bg, top)
}

fn select(doc: &mut Document, rect: IRect) {
    let canvas = doc.canvas();
    apply(doc, rectangle(rect, canvas), SelectOp::Replace, 0.0);
}

#[test]
fn a_flat_file_opens_as_background_and_a_transparent_one_as_layer_0() {
    let opaque = temp("opaque.png");
    RgbaImage::from_pixel(300, 300, image::Rgba(RED))
        .save(&opaque)
        .unwrap();
    let doc = io::open(&opaque).unwrap().doc;
    let layer = doc.active_layer().unwrap();
    assert_eq!(layer.props.name, "Background");
    assert!(doc.background().is_some() && layer.locks().position);
    let clear = temp("clear.png");
    RgbaImage::from_pixel(300, 300, image::Rgba([0, 0, 255, 128]))
        .save(&clear)
        .unwrap();
    let doc = io::open(&clear).unwrap().doc;
    assert_eq!(doc.active_layer().unwrap().props.name, "Layer 0");
    assert!(doc.background().is_none());
}

#[test]
fn the_background_stays_at_the_bottom() {
    let (mut doc, bg, top) = picture();
    assert!(!doc.raise(bg, true), "the Background does not move up");
    assert!(!doc.move_layer(bg, None, 2));
    // Nothing goes below it.
    assert!(doc.move_layer(top, None, 0));
    assert_eq!(doc.root(), &[bg, top]);
    let below = Layer::raster(doc.allocate_id(), "Below");
    let below = doc.insert_at(below, None, 0);
    assert_eq!(doc.root(), &[bg, below, top]);
    assert!(doc.group_layer(bg).is_none());
}

#[test]
fn clearing_the_background_leaves_the_paper_colour() {
    let (mut doc, bg, top) = picture();
    doc.paper = [0, 0, 255, 255];
    select(&mut doc, IRect::new(290, 90, 100, 100));
    assert!(select::pixels::clear(&mut doc, bg));
    assert_eq!(doc.layer(bg).unwrap().pixel8(295, 95), [0, 0, 255, 255]);
    // An ordinary layer still goes transparent.
    assert!(select::pixels::clear(&mut doc, top));
    assert_eq!(doc.layer(top).unwrap().pixel8(310, 110)[3], 0);
}

#[test]
fn moved_pixels_leave_the_paper_colour_on_the_background() {
    let (mut doc, bg, _) = picture();
    doc.paper = [0, 255, 0, 255];
    doc.layer_mut(bg)
        .unwrap()
        .write_canvas8(IRect::new(0, 0, 10, 10), &[RED; 100]);
    select(&mut doc, IRect::new(0, 0, 10, 10));
    let float = Floating::lift(&doc, bg, false).unwrap();
    let moved = float.placed(&doc, (20, 0)).unwrap();
    let layer = moved.layer(bg).unwrap();
    assert_eq!(layer.pixel8(5, 5), [0, 255, 0, 255]);
    assert_eq!(layer.pixel8(25, 5), RED);
}

#[test]
fn layer_from_background_and_back() {
    let (mut doc, bg, top) = picture();
    assert_eq!(doc.layer_from_background("Layer 0"), Some(bg));
    assert!(doc.background().is_none() && !doc.layer(bg).unwrap().locks().position);
    assert_eq!(doc.layer(bg).unwrap().props.name, "Layer 0");
    // Background from Layer: the red square layer goes to the bottom, its
    // transparent parts take the paper colour.
    doc.paper = [10, 20, 30, 255];
    assert!(doc.background_from_layer(top));
    assert_eq!(doc.root(), &[top, bg]);
    let layer = doc.layer(top).unwrap();
    assert_eq!(
        (layer.props.name.as_str(), layer.is_background()),
        ("Background", true)
    );
    assert_eq!(layer.pixel8(310, 110), RED);
    assert_eq!(layer.pixel8(10, 10), [10, 20, 30, 255]);
    assert!(!doc.background_from_layer(bg), "only one Background");
}

#[test]
fn flatten_and_merge_visible_make_a_background() {
    let mut doc = Document::new(600, 400, None);
    let id = doc.active.unwrap();
    doc.layer_mut(id)
        .unwrap()
        .write_canvas8(IRect::new(0, 0, 10, 10), &[RED; 100]);
    let flat = doc.flatten_image();
    let layer = doc.layer(flat).unwrap();
    assert!(layer.is_background() && layer.props.name == "Background");
    assert_eq!(
        layer.pixel8(300, 300),
        [255; 4],
        "transparency becomes white"
    );
    let (mut doc, _, _) = picture();
    let merged = doc.merge_visible().unwrap();
    assert_eq!(doc.background(), Some(merged));
    assert_eq!(doc.layer(merged).unwrap().pixel8(310, 110), RED);
}

#[test]
fn a_bigger_canvas_is_filled_with_the_paper_colour_on_the_background() {
    let (mut doc, bg, top) = picture();
    doc.paper = [0, 0, 0, 255];
    assert!(crop(&mut doc, IRect::new(-50, 0, 700, 400), false));
    assert_eq!(doc.layer(bg).unwrap().pixel8(10, 10), [0, 0, 0, 255]);
    assert_eq!(doc.layer(top).unwrap().pixel8(10, 10)[3], 0);
}

#[test]
fn a_mask_or_a_copy_makes_an_ordinary_layer() {
    let (mut doc, bg, _) = picture();
    let copy = doc.duplicate(bg).unwrap();
    assert!(!doc.layer(copy).unwrap().is_background());
    assert_eq!(doc.background(), Some(bg));
    assert!(add_mask(&mut doc, bg, MaskStart::RevealAll));
    assert!(doc.background().is_none());
    assert_eq!(doc.layer(bg).unwrap().props.name, "Layer 0");
}

#[test]
fn psd_files_keep_the_background() {
    let (doc, _, _) = picture();
    let (bytes, _) = io::psd::to_bytes(&doc).unwrap();
    let back = io::psd::from_bytes(&bytes).unwrap().doc;
    let bg = back.background().unwrap();
    assert_eq!(back.layer(bg).unwrap().props.name, "Background");
    // An opaque bottom layer that is not a Background stays ordinary.
    let (mut doc, bg, _) = picture();
    doc.layer_from_background("Layer 0");
    let (bytes, _) = io::psd::to_bytes(&doc).unwrap();
    let back = io::psd::from_bytes(&bytes).unwrap().doc;
    assert!(back.background().is_none());
    assert!(back.layers().any(|l| l.props.name == "Layer 0"));
    let _ = bg;
}
