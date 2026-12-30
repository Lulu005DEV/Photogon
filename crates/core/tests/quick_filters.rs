//! Average, Blur More, Sharpen Edges, Sharpen More and HSB/HSL on a layer.

#![allow(clippy::unwrap_used)]

use photogon_core::composite::render_display;
use photogon_core::filter::fx::{Fx, FxKind};
use photogon_core::filter::{Filter, apply_to_layer};
use photogon_core::{Document, IRect, Plane, Rgba8};

/// 640 × 480: soft gradient on the left, a hard black and white edge right.
fn page() -> Document {
    let mut doc = Document::new(640, 480, Some([255; 4]));
    let px: Vec<Rgba8> = (0..640 * 480)
        .map(|i| {
            let x = i % 640;
            if x < 320 {
                let v = (x / 2) as u8;
                [v, 100, 200, 255]
            } else if x < 480 {
                [60, 60, 60, 255]
            } else {
                [190, 190, 190, 255]
            }
        })
        .collect();
    let canvas = doc.canvas();
    doc.active_layer_mut().unwrap().write_canvas8(canvas, &px);
    doc
}

fn run(doc: &mut Document, kind: FxKind) {
    let id = doc.active.unwrap();
    assert!(apply_to_layer(doc, id, Filter::Fx(Fx::new(kind))));
}

fn at(doc: &Document, x: i32, y: i32) -> Rgba8 {
    render_display(doc, IRect::new(x, y, 1, 1))[0]
}

#[test]
fn average_counts_only_what_is_selected() {
    let mut doc = page();
    // An L of the dark and the light gray: three parts dark, one part light.
    let mut selection = Plane::new(0u8);
    for y in 100..300 {
        for x in 440..520 {
            let dark = x < 480;
            if dark || y < 100 + 200 / 3 {
                selection.set(x, y, 255);
            }
        }
    }
    doc.selection = Some(selection);
    run(&mut doc, FxKind::Average);
    let [r, g, b, a] = at(&doc, 450, 200);
    assert!(
        (91..=93).contains(&r) && r == g && g == b && a == 255,
        "{r} {g} {b}"
    );
    assert_eq!(at(&doc, 510, 120), [r, g, b, 255]);
    assert_eq!(at(&doc, 510, 290), [190, 190, 190, 255], "not selected");
}

#[test]
fn sharpen_edges_leaves_smooth_areas_and_more_does_not_stop_there() {
    let before = page();
    let mut edges = before.clone();
    run(&mut edges, FxKind::SharpenEdges);
    assert_eq!(at(&edges, 100, 200), at(&before, 100, 200));
    assert!(at(&edges, 479, 200)[0] < 60 && at(&edges, 480, 200)[0] > 190);
    let mut more = before.clone();
    run(&mut more, FxKind::SharpenMore);
    assert!(at(&more, 480, 200)[0] > 200);
}

#[test]
fn blur_more_softens_more_than_blur() {
    let step = |kind| {
        let mut doc = page();
        run(&mut doc, kind);
        i32::from(at(&doc, 480, 200)[0]) - i32::from(at(&doc, 479, 200)[0])
    };
    let (blur, more) = (step(FxKind::Blur), step(FxKind::BlurMore));
    assert!(more < blur && blur < 130, "{blur} {more}");
}

#[test]
fn hsb_rows_hold_hue_saturation_and_brightness() {
    let mut doc = Document::new(640, 480, Some([255, 0, 0, 255]));
    run(&mut doc, FxKind::HsbHsl);
    assert_eq!(at(&doc, 5, 5), [0, 255, 255, 255]);
    let id = doc.active.unwrap();
    let mut back = Fx::new(FxKind::HsbHsl);
    (back.values[0], back.values[1]) = (1.0, 0.0);
    apply_to_layer(&mut doc, id, Filter::Fx(back));
    assert_eq!(at(&doc, 5, 5), [255, 0, 0, 255]);
}
