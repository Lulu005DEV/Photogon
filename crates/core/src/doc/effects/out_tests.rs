#![allow(clippy::unwrap_used)]

use super::*;
use crate::color::{Rgba8, WHITE};
use crate::composite::render_display;
use crate::doc::{Bevel, ColorOverlay, DropShadow, InnerShadow, Outline};
use crate::geom::IRect;

const RED: Rgba8 = [200, 40, 40, 255];

/// A red square with a good many effects on white.
fn styled() -> (Document, LayerId) {
    let mut doc = Document::new(640, 420, Some(WHITE));
    let mut layer = Layer::raster(doc.allocate_id(), "Badge");
    let area = IRect::new(200, 100, 220, 180);
    let red = crate::color::to_f32(RED);
    layer.pixels.write_rect(area, &vec![red; area.area()]);
    layer.props.effects = LayerEffects {
        drop_shadow: vec![DropShadow {
            distance: 14.0,
            size: 18.0,
            ..DropShadow::default()
        }],
        inner_shadow: vec![InnerShadow::inner()],
        color_overlay: vec![ColorOverlay {
            color: [40, 90, 200, 255],
            opacity: 0.5,
            ..ColorOverlay::default()
        }],
        stroke: vec![Outline {
            size: 4.0,
            ..Outline::default()
        }],
        bevel: Some(Bevel::default()),
        ..LayerEffects::default()
    };
    let id = doc.insert_top(layer);
    (doc, id)
}

fn apart(a: &Document, b: &Document) -> f32 {
    let (a, b) = (render_display(a, a.canvas()), render_display(b, b.canvas()));
    let each = a.iter().zip(&b).map(|(a, b)| {
        let d = (0..3).map(|c| f32::from(a[c].abs_diff(b[c])));
        d.fold(0.0, f32::max)
    });
    each.sum::<f32>() / a.len() as f32
}

#[test]
fn every_effect_becomes_a_layer_and_the_picture_stays() {
    let (mut doc, id) = styled();
    let before = doc.clone();
    assert_eq!(doc.style_to_layers(id), 6);
    let names: Vec<&str> = doc
        .root()
        .iter()
        .map(|&i| doc.layer(i).unwrap().props.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "Background",
            "Badge's Drop Shadow",
            "Badge",
            "Badge's Color Fill",
            "Badge's Inner Shadow",
            "Badge's Stroke",
            "Badge's Bevel Shadows",
            "Badge's Bevel Highlights",
        ]
    );
    let clipped = |n: usize| doc.layer(doc.root()[n]).unwrap().props.clipped;
    assert!(!clipped(1) && !clipped(2) && clipped(3) && clipped(4) && !clipped(5));
    assert!(!doc.layer(id).unwrap().props.effects.any_enabled());
    let apart = apart(&before, &doc);
    assert!(apart < 0.6, "{apart}");
    assert_eq!(doc.style_to_layers(id), 0, "nothing is left to do");
}

#[test]
fn a_rasterized_style_looks_the_same_and_the_opacity_stays() {
    let (mut doc, id) = styled();
    doc.layer_mut(id).unwrap().props.opacity = 0.6;
    let before = doc.clone();
    assert!(doc.rasterize_style(id));
    let layer = doc.layer(id).unwrap();
    assert!(layer.props.effects.is_empty() && layer.props.opacity == 0.6);
    let apart = apart(&before, &doc);
    assert!(apart < 0.6, "{apart}");
    assert!(!doc.rasterize_style(id));
}
