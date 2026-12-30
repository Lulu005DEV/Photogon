//! Apply Image and Calculations.

#![allow(clippy::unwrap_used)]

use photogon_core::blend::BlendMode;
use photogon_core::calc::{
    ApplyImage, Calculation, Component, Operand, Source, Target, apply_image, calculate,
};
use photogon_core::doc::{ChannelKind, Document, Layer};
use photogon_core::history::History;
use photogon_core::select::{self, SelectOp, rectangle};
use photogon_core::{IRect, LayerId, Plane};

fn fill(doc: &mut Document, id: LayerId, v: f32) {
    let canvas = doc.canvas();
    let data = vec![[v, v, v, 1.0]; canvas.area()];
    doc.layer_mut(id).unwrap().pixels.write_rect(canvas, &data);
}

/// A 20×10 document with a gray 0.5 background and a layer on top.
fn two_layers(top: f32) -> (Document, LayerId, LayerId) {
    let mut doc = Document::new(20, 10, None);
    let bottom = doc.active.unwrap();
    fill(&mut doc, bottom, 0.5);
    let id = doc.allocate_id();
    doc.insert_top(Layer::raster(id, "Top"));
    fill(&mut doc, id, top);
    doc.active = Some(bottom);
    (doc, bottom, id)
}

fn pixel(doc: &Document, id: LayerId, x: i32) -> [u8; 4] {
    doc.layer(id).unwrap().pixel8(x, 5)
}

fn params(source: Source, blend: BlendMode, opacity: f32, target: Target) -> ApplyImage {
    ApplyImage {
        source: Operand::new(source, Component::Whole),
        blend,
        opacity,
        target,
    }
}

#[test]
fn multiply_from_another_layer() {
    let (mut doc, bottom, top) = two_layers(0.5);
    let p = params(Source::Layer(top), BlendMode::Multiply, 1.0, Target::Whole);
    assert!(apply_image(&mut doc, &p));
    assert_eq!(pixel(&doc, bottom, 3), [64, 64, 64, 255]);
}

#[test]
fn opacity_inversion_and_single_channels() {
    let (mut doc, bottom, top) = two_layers(1.0);
    let mut p = params(Source::Layer(top), BlendMode::Normal, 0.5, Target::Whole);
    assert!(apply_image(&mut doc, &p));
    assert_eq!(pixel(&doc, bottom, 0), [192, 192, 192, 255]);
    let (mut doc, bottom, top) = two_layers(1.0);
    p.source.invert = true;
    p.opacity = 1.0;
    p.source.source = Source::Layer(top);
    assert!(apply_image(&mut doc, &p));
    assert_eq!(
        pixel(&doc, bottom, 0),
        [0, 0, 0, 255],
        "white inverted is black"
    );
    let (mut doc, bottom, top) = two_layers(1.0);
    let red_only = params(Source::Layer(top), BlendMode::Normal, 1.0, Target::One(0));
    assert!(apply_image(&mut doc, &red_only));
    assert_eq!(pixel(&doc, bottom, 0), [255, 128, 128, 255]);
}

#[test]
fn only_the_selection_changes_and_it_is_one_undo_step() {
    let (mut doc, bottom, top) = two_layers(1.0);
    let canvas = doc.canvas();
    select::apply(
        &mut doc,
        rectangle(canvas, IRect::new(0, 0, 10, 10)),
        SelectOp::Replace,
        0.0,
    );
    let before = doc.clone();
    let p = params(Source::Layer(top), BlendMode::Normal, 1.0, Target::Whole);
    assert!(apply_image(&mut doc, &p));
    assert_eq!(
        (pixel(&doc, bottom, 3)[0], pixel(&doc, bottom, 15)[0]),
        (255, 128)
    );
    let mut history = History::default();
    assert!(history.commit("Apply Image", &before, &doc));
    history.undo(&mut doc);
    assert_eq!(pixel(&doc, bottom, 3)[0], 128);
}

#[test]
fn channels_and_transparency_are_sources() {
    let (mut doc, bottom, _) = two_layers(1.0);
    let id = doc.add_channel(None, ChannelKind::Alpha, Plane::new(255));
    let p = params(Source::Channel(id), BlendMode::Normal, 1.0, Target::Whole);
    assert!(apply_image(&mut doc, &p));
    assert_eq!(pixel(&doc, bottom, 0)[0], 255);
    let (mut doc, bottom, _) = two_layers(1.0);
    let mut t = params(Source::Merged, BlendMode::Multiply, 1.0, Target::Whole);
    t.source.component = Component::Transparency;
    assert!(apply_image(&mut doc, &t));
    assert_eq!(
        pixel(&doc, bottom, 0)[0],
        128,
        "opaque white leaves it as it was"
    );
}

#[test]
fn a_missing_source_or_a_locked_layer_does_nothing() {
    let (mut doc, bottom, _) = two_layers(1.0);
    let p = params(
        Source::Layer(LayerId(999)),
        BlendMode::Normal,
        1.0,
        Target::Whole,
    );
    assert!(!apply_image(&mut doc, &p));
    doc.layer_mut(bottom).unwrap().props.locks.pixels = true;
    let q = params(Source::Merged, BlendMode::Normal, 1.0, Target::Whole);
    assert!(!apply_image(&mut doc, &q));
}

#[test]
fn calculations_blend_two_channels_into_a_plane() {
    let (mut doc, _, top) = two_layers(0.5);
    let canvas = doc.canvas();
    let mut left = Plane::new(0);
    left.update_rect(IRect::new(0, 0, 10, 10), |_, _, _| 255);
    let a = doc.add_channel(None, ChannelKind::Alpha, left);
    let calc = Calculation {
        a: Operand::new(Source::Channel(a), Component::Gray),
        b: Operand::new(Source::Layer(top), Component::Gray),
        blend: BlendMode::Multiply,
        opacity: 1.0,
    };
    let plane = calculate(&doc, &calc).unwrap();
    assert_eq!((plane.get(3, 5), plane.get(15, 5)), (128, 0));
    let mut inverted = calc;
    inverted.a.invert = true;
    let plane = calculate(&doc, &inverted).unwrap();
    assert_eq!((plane.get(3, 5), plane.get(15, 5)), (0, 128));
    let mut half = calc;
    half.opacity = 0.5;
    let plane = calculate(&doc, &half).unwrap();
    assert_eq!(plane.get(3, 5), 192, "halfway between 255 and 128");
    let gone = Calculation {
        b: Operand::new(Source::Layer(LayerId(99)), Component::Gray),
        ..calc
    };
    assert!(calculate(&doc, &gone).is_none());
    assert_eq!(plane.read_rect(canvas).len(), canvas.area());
}
