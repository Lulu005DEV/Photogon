//! 0.3 Phase 19.3: smoothing and its ways, and one color for a stroke.

#![allow(clippy::unwrap_used)]

use photogon_core::paint::{BrushSettings, Smooth, Stroke, StrokeKit, StrokeMode};
use photogon_core::{Document, LayerId};

const INK: [u8; 4] = [0, 0, 0, 255];

fn page() -> (Document, LayerId) {
    let mut doc = Document::new(300, 120, None);
    let id = doc.active.unwrap();
    doc.layer_mut(id).unwrap().props.background = false;
    (doc, id)
}

fn hard(size: f32) -> BrushSettings {
    BrushSettings {
        size,
        hardness: 1.0,
        ..BrushSettings::default()
    }
}

/// Where the line ends after the pointer went from 40 to 260.
fn end(amount: f32, smooth: Smooth, rest: f32, zoom: f32) -> usize {
    let mut b = hard(10.0);
    (b.smoothing, b.smooth) = (amount, smooth);
    let (mut doc, id) = page();
    let kit = StrokeKit {
        zoom,
        ..StrokeKit::default()
    };
    let mode = StrokeMode::Paint(INK);
    let mut s = Stroke::begin_with(&mut doc, id, mode, b, kit, (40.0, 60.0)).unwrap();
    for x in (50..=260).step_by(10) {
        s.line_to(&mut doc, (x as f32, 60.0));
    }
    if rest > 0.0 {
        for _ in 0..200 {
            if !s.rest(&mut doc, rest / 200.0) {
                break;
            }
        }
    }
    s.finish(&mut doc);
    let canvas = doc.canvas();
    let px = doc.layer(id).unwrap().read_canvas8(canvas);
    (0..300).rev().find(|x| px[60 * 300 + x][3] > 127).unwrap()
}

#[test]
fn smoothing_lags_catches_up_and_pulls_a_string() {
    let how = Smooth::default();
    assert_eq!(end(0.0, how, 0.0, 1.0), 264);
    let lagging = end(0.8, how, 0.0, 1.0);
    assert!((200..245).contains(&lagging), "{lagging}");
    assert!(end(0.8, how, 1.0, 1.0) >= 263, "it goes on while one waits");
    let at_end = Smooth {
        at_end: true,
        ..how
    };
    assert_eq!(end(0.8, at_end, 0.0, 1.0), 264);
    let still = Smooth {
        catch_up: false,
        ..how
    };
    assert_eq!(end(0.8, still, 1.0, 1.0), lagging);
    assert!(end(0.8, how, 0.0, 9.0) > lagging, "less of it from near");
    // The string is as long as the amount says.
    let string = Smooth {
        pulled: true,
        zoom: false,
        ..how
    };
    let pulled = end(0.5, string, 1.0, 1.0);
    assert!(pulled.abs_diff(264 - 50) < 3, "{pulled}");
}

#[test]
fn a_short_move_on_a_slack_string_paints_nothing_new() {
    let mut b = hard(10.0);
    b.smoothing = 0.6;
    b.smooth.pulled = true;
    let (mut doc, id) = page();
    let mode = StrokeMode::Paint(INK);
    let mut s = Stroke::begin(&mut doc, id, mode, b, (100.0, 60.0)).unwrap();
    s.line_to(&mut doc, (140.0, 60.0));
    assert_eq!(s.ends().0, (100.0, 60.0));
    s.line_to(&mut doc, (180.0, 60.0));
    assert!((s.ends().0.0 - 120.0).abs() < 0.01, "{:?}", s.ends());
    assert!((s.string().unwrap() - 60.0).abs() < 0.01);
}

#[test]
fn one_color_for_a_whole_stroke_and_one_for_each_dab() {
    let mut b = hard(20.0);
    b.colour.hue = 1.0;
    b.spacing = 1.0;
    let colors = |per_stroke: bool| {
        let mut b = b;
        b.colour.per_stroke = per_stroke;
        let (mut doc, id) = page();
        let mode = StrokeMode::Paint([200, 40, 40, 255]);
        let mut s = Stroke::begin(&mut doc, id, mode, b, (40.0, 60.0)).unwrap();
        s.line_to(&mut doc, (260.0, 60.0));
        s.finish(&mut doc);
        let layer = doc.layer(id).unwrap();
        let mut all: Vec<_> = (40..260)
            .step_by(20)
            .map(|x| layer.pixels.get8(x, 60))
            .collect();
        all.dedup();
        all.len()
    };
    assert_eq!(colors(true), 1);
    assert!(colors(false) > 6);
}
