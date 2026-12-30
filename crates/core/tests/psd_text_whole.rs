//! What a PSD says once for all of a text.

#![allow(clippy::unwrap_used)]

mod common;

use photogon_core::doc::{Caps, CharStyle, Document, Layer, LayerKind, StyleRun, TextSpec};
use photogon_core::io::psd::{from_bytes, to_bytes};

/// Text all in one style has no runs in a PSD: what its characters look like
/// is said once for all of it.
#[test]
fn what_the_whole_text_says_survives() {
    let mut s = TextSpec {
        text: "Hello big world\nSecond line here".into(),
        family: "Outfit".into(),
        size: 28.0,
        transform: [1.0, 0.0, 0.0, 1.0, 30.0, 70.0],
        ..TextSpec::default()
    };
    let looks = CharStyle {
        caps: Some(Caps::Small),
        h_scale: Some(1.5),
        baseline: Some(4.0),
        underline: Some(true),
        features: Some(vec!["-liga".into()]),
        ..CharStyle::default()
    };
    s.runs = vec![StyleRun {
        len: s.text.chars().count(),
        style: looks.clone(),
    }];
    let mut doc = Document::new(400, 240, Some([255; 4]));
    let id = doc.allocate_id();
    let mut layer = Layer::new(id, "Words", LayerKind::Text(Box::new(s.clone())));
    layer.pixels = photogon_core::Pixels::from_u8(common::fonts().render(&s), doc.depth);
    doc.insert_top(layer);
    let back = from_bytes(&to_bytes(&doc).unwrap().0).unwrap().doc;
    let spec = back.layers().find_map(|l| match &l.props.kind {
        LayerKind::Text(spec) => Some(spec),
        _ => None,
    });
    let spec = spec.unwrap();
    assert_eq!(spec.runs.len(), 1);
    assert_eq!(spec.runs[0].style, looks);
}
