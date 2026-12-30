//! Bit depth through filters, the project file and mixed-depth layers.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::filter::{self, Filter};
use photogon_core::io::project;
use photogon_core::{Depth, Document, IRect};

fn deep(depth: Depth, w: u32, h: u32) -> Document {
    let mut doc = Document::new(w, h, Some(WHITE));
    assert!(doc.set_depth(depth));
    doc
}

#[test]
fn blur_spreads_hdr_light_without_clipping_it() {
    let mut doc = deep(Depth::Float, 40, 40);
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    layer.write_canvas(IRect::new(0, 0, 40, 40), &vec![[0.0, 0.0, 0.0, 1.0]; 1600]);
    layer.write_canvas(IRect::new(20, 20, 1, 1), &[[16.0, 16.0, 16.0, 1.0]]);
    assert!(filter::apply_to_layer(
        &mut doc,
        id,
        Filter::GaussianBlur { radius: 0.8 }
    ));
    let pixels = doc.active_layer().unwrap().read_canvas(doc.canvas());
    let total: f32 = pixels.iter().map(|p| p[0]).sum();
    assert!((total - 16.0).abs() < 0.2, "light is conserved: {total}");
    assert!(
        pixels.iter().any(|p| p[0] > 1.0),
        "highlights stay above white"
    );
}

#[test]
fn project_files_keep_every_depth() {
    for depth in [Depth::Sixteen, Depth::Float] {
        let mut doc = deep(depth, 300, 20);
        let id = doc.active.unwrap();
        doc.layer_mut(id)
            .unwrap()
            .write_canvas(IRect::new(280, 4, 1, 1), &[[3.0, 0.123_456, 0.5, 1.0]]);
        let back = project::from_bytes(&project::to_bytes(&doc).unwrap())
            .unwrap()
            .doc;
        assert_eq!(back.depth, depth);
        let pixels = back.active_layer().unwrap().pixels.get(280, 4);
        let expect = if depth == Depth::Float { 3.0 } else { 1.0 };
        assert_eq!(pixels[0], expect, "{depth:?}");
        assert!((pixels[1] - 0.123_456).abs() < 0.000_02, "{depth:?}");
    }
}

#[test]
fn stray_eight_bit_layers_are_brought_to_the_document_depth() {
    let mut doc = deep(Depth::Sixteen, 20, 20);
    let mut layer = photogon_core::Layer::raster(doc.allocate_id(), "Text");
    layer.write_canvas8(IRect::new(0, 0, 4, 4), &[[255, 0, 0, 255]; 16]);
    doc.insert_top(layer);
    assert_eq!(doc.active_layer().unwrap().pixels.depth(), Depth::Eight);
    assert!(doc.match_depth());
    assert_eq!(doc.active_layer().unwrap().pixels.depth(), Depth::Sixteen);
    assert!(!doc.match_depth());
}
