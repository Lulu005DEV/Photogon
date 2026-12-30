//! Fill opacity, Blend If, knockout and channel blending in PSD and project
//! files.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::doc::{BlendRange, Knockout};
use photogon_core::io::{project, psd};
use photogon_core::{Document, IRect, Layer};

fn doc() -> Document {
    let mut doc = Document::new(64, 64, Some(WHITE));
    let rect = IRect::new(4, 4, 30, 30);
    let mut layer = Layer::raster(doc.allocate_id(), "Mixed");
    layer.write_canvas8(rect, &vec![[255, 0, 0, 255]; rect.area()]);
    let adv = &mut layer.props.advanced;
    adv.fill = 0.4;
    adv.knockout = Knockout::Shallow;
    adv.channels = [false, false, true];
    adv.blend_if.this[0] = BlendRange {
        lo: 10,
        lo_soft: 30,
        hi_soft: 200,
        hi: 240,
    };
    adv.blend_if.under[2] = BlendRange {
        lo: 0,
        lo_soft: 0,
        hi_soft: 90,
        hi: 120,
    };
    doc.insert_top(layer);
    doc
}

fn mixed(doc: &Document) -> &Layer {
    doc.layers().find(|l| l.props.name == "Mixed").unwrap()
}

#[test]
fn survive_a_psd_round_trip() {
    let doc = doc();
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let back = psd::from_bytes(&bytes).unwrap().doc;
    let (a, b) = (mixed(&doc).props.advanced, mixed(&back).props.advanced);
    assert!((a.fill - b.fill).abs() < 0.005, "{} {}", a.fill, b.fill);
    assert_eq!(a.knockout, b.knockout);
    assert_eq!(a.blend_if, b.blend_if);
    assert_eq!(a.channels, b.channels);
}

#[test]
fn deep_knockout_stays_deep() {
    let mut doc = doc();
    let id = mixed(&doc).id;
    doc.layer_mut(id).unwrap().props.advanced.knockout = Knockout::Deep;
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let back = psd::from_bytes(&bytes).unwrap().doc;
    assert_eq!(mixed(&back).props.advanced.knockout, Knockout::Deep);
}

#[test]
fn survive_the_project_format() {
    let doc = doc();
    let back = project::from_bytes(&project::to_bytes(&doc).unwrap())
        .unwrap()
        .doc;
    assert_eq!(mixed(&back).props.advanced, mixed(&doc).props.advanced);
}
