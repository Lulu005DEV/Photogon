//! Image Size: methods, layers, styles.

#![allow(clippy::unwrap_used)]

use photogon_core::doc::{DropShadow, LayerEffects, Outline};
use photogon_core::text::FontLibrary;
use photogon_core::transform::{Method, scale_image};
use photogon_core::{Document, IRect, Px};

/// A 600 × 400 picture: soft waves, with a hard-edged block on them.
fn picture() -> Document {
    let mut doc = Document::new(600, 400, Some([255; 4]));
    let px: Vec<Px> = (0..600 * 400)
        .map(|i| {
            let (x, y) = ((i % 600) as f32, (i / 600) as f32);
            let wave = 0.5 + 0.35 * (x / 23.0).sin() * (y / 31.0).cos();
            let block = (200.0..320.0).contains(&x) && (120.0..260.0).contains(&y);
            let v = if block { 0.05 } else { wave };
            [v, v * 0.9, 1.0 - v, 1.0]
        })
        .collect();
    let canvas = doc.canvas();
    doc.active_layer_mut().unwrap().write_canvas(canvas, &px);
    doc
}

fn scaled(size: (u32, u32), method: Method) -> Document {
    let mut doc = picture();
    assert!(scale_image(
        &mut doc,
        size,
        method,
        true,
        &mut FontLibrary::empty()
    ));
    assert_eq!((doc.width, doc.height), size);
    doc
}

/// The biggest jump between neighbours along the row through the block.
fn steepest(doc: &Document, y: i32) -> i32 {
    let row = photogon_core::composite::render_display(doc, IRect::new(0, y, doc.width as i32, 1));
    row.windows(2)
        .map(|p| (i32::from(p[0][2]) - i32::from(p[1][2])).abs())
        .max()
        .unwrap()
}

#[test]
fn every_method_covers_the_whole_canvas() {
    for (method, name) in Method::ALL {
        for size in [(300, 200), (451, 300), (900, 600)] {
            let doc = scaled(size, method);
            let flat = photogon_core::composite::flatten(&doc);
            assert!(flat.iter().all(|p| p[3] == 255), "{name} at {size:?}");
        }
    }
}

#[test]
fn enlarging_methods_go_from_soft_to_hard() {
    let edge = |m| steepest(&scaled((1800, 1200), m), 600);
    let (soft, plain) = (edge(Method::BicubicSmoother), edge(Method::Bicubic));
    let (detail, hard) = (edge(Method::PreserveDetails), edge(Method::Nearest));
    assert!(
        soft < plain && plain < detail && detail < hard,
        "{soft} {plain} {detail} {hard}"
    );
    // Automatic is Preserve Details here.
    assert_eq!(edge(Method::Automatic), detail);
}

#[test]
fn reducing_averages_every_pixel_away() {
    // Fine stripes: at a quarter of the size only their average is left.
    let mut doc = Document::new(800, 600, Some([255; 4]));
    let px: Vec<Px> = (0..800 * 600)
        .map(|i| {
            let v = if i % 2 == 0 { 0.2 } else { 0.8 };
            [v, v, v, 1.0]
        })
        .collect();
    let canvas = doc.canvas();
    doc.active_layer_mut().unwrap().write_canvas(canvas, &px);
    let size = (200, 150);
    scale_image(
        &mut doc,
        size,
        Method::Automatic,
        true,
        &mut FontLibrary::empty(),
    );
    let row = photogon_core::composite::render_display(&doc, IRect::new(20, 70, 160, 1));
    let (low, high) = row
        .iter()
        .fold((255, 0), |(l, h), p| (p[0].min(l), p[0].max(h)));
    assert!(
        high - low <= 2 && (125..=130).contains(&low),
        "{low} {high}"
    );
}

#[test]
fn styles_scale_only_when_asked() {
    let style = || LayerEffects {
        drop_shadow: vec![DropShadow {
            distance: 10.0,
            size: 8.0,
            ..DropShadow::default()
        }],
        stroke: vec![Outline {
            size: 4.0,
            ..Outline::default()
        }],
        ..LayerEffects::default()
    };
    for (scale, distance, line) in [(true, 5.0, 2.0), (false, 10.0, 4.0)] {
        let mut doc = picture();
        doc.active_layer_mut().unwrap().props.effects = style();
        let size = (300, 200);
        scale_image(
            &mut doc,
            size,
            Method::Bicubic,
            scale,
            &mut FontLibrary::empty(),
        );
        let fx = &doc.active_layer().unwrap().props.effects;
        assert!((fx.drop_shadow[0].distance - distance).abs() < 1e-4);
        assert!((fx.stroke[0].size - line).abs() < 1e-4);
    }
}
