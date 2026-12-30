//! A layer with effects, opacity and fill that becomes a smart object.

#![allow(clippy::unwrap_used)]

use photogon_core::composite::render_display;
use photogon_core::doc::{LayerEffects, Outline, Shadow};
use photogon_core::{Document, IRect, Layer, LayerKind};

#[test]
fn effects_go_into_the_smart_object_and_the_picture_stays_the_same() {
    let mut doc = Document::new(80, 80, Some([255; 4]));
    let id = doc.allocate_id();
    let mut layer = Layer::raster(id, "Styled");
    let rect = IRect::new(20, 20, 30, 30);
    layer.write_canvas8(rect, &vec![[200, 40, 30, 255]; rect.area()]);
    layer.props.opacity = 0.5;
    layer.props.advanced.fill = 0.4;
    layer.props.effects = LayerEffects {
        stroke: vec![Outline::default()],
        drop_shadow: vec![Shadow::default()],
        ..LayerEffects::default()
    };
    doc.insert_top(layer);
    let before = render_display(&doc, doc.canvas());
    assert!(doc.convert_to_smart(id));
    let layer = doc.layer(id).unwrap();
    assert!(!layer.props.effects.any_enabled(), "they are not outside");
    assert_eq!((layer.props.opacity, layer.props.advanced.fill), (1.0, 1.0));
    let LayerKind::Smart(spec) = &layer.props.kind else {
        panic!("a smart object");
    };
    let inside = doc.contents(spec.source).unwrap();
    assert!(inside.layers().any(|l| l.props.effects.any_enabled()));
    let after = render_display(&doc, doc.canvas());
    let far = |a: &[u8; 4], b: &[u8; 4]| (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap_or(0);
    let worst = before.iter().zip(&after).map(|(a, b)| far(a, b)).max();
    assert!(worst.unwrap() <= 2, "off by {worst:?}");
}
