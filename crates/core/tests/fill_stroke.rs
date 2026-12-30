//! Edit > Fill and Edit > Stroke.

#![allow(clippy::unwrap_used)]

use photogon_core::blend::BlendMode;
use photogon_core::fill::Pattern;
use photogon_core::select::fill_with::{Location, Paint, Style, fill, stroke};
use photogon_core::select::{SelectOp, apply, rectangle};
use photogon_core::{Document, IRect, Layer, LayerId};

const RED: [u8; 4] = [255, 0, 0, 255];

/// A 600 x 400 picture: grey everywhere, and an empty layer on top, active.
fn picture() -> (Document, LayerId, LayerId) {
    let mut doc = Document::new(600, 400, Some([128, 128, 128, 255]));
    let grey = doc.active.unwrap();
    let top = Layer::raster(doc.allocate_id(), "Layer 1");
    let top = doc.insert_above_active(top);
    (doc, grey, top)
}

fn select(doc: &mut Document, rect: IRect) {
    let canvas = doc.canvas();
    apply(doc, rectangle(rect, canvas), SelectOp::Replace, 0.0);
}

fn px(doc: &Document, id: LayerId, x: i32, y: i32) -> [u8; 4] {
    doc.layer(id).unwrap().pixel8(x, y)
}

#[test]
fn fill_uses_mode_and_opacity() {
    let (mut doc, grey, _) = picture();
    select(&mut doc, IRect::new(0, 0, 300, 400));
    let multiply = Style {
        mode: BlendMode::Multiply,
        ..Style::default()
    };
    assert!(fill(&mut doc, grey, &Paint::Colour(RED), multiply));
    assert_eq!(px(&doc, grey, 10, 10), [128, 0, 0, 255]);
    assert_eq!(
        px(&doc, grey, 400, 10),
        [128, 128, 128, 255],
        "outside the selection"
    );
    let half = Style {
        opacity: 0.5,
        ..Style::default()
    };
    select(&mut doc, IRect::new(300, 0, 300, 400));
    assert!(fill(&mut doc, grey, &Paint::Colour([0, 0, 0, 255]), half));
    assert_eq!(px(&doc, grey, 400, 10), [64, 64, 64, 255]);
}

#[test]
fn preserve_transparency_leaves_empty_pixels_empty() {
    let (mut doc, _, top) = picture();
    doc.layer_mut(top)
        .unwrap()
        .write_canvas8(IRect::new(0, 0, 10, 10), &[[0, 255, 0, 128]; 100]);
    let keep = Style {
        preserve: true,
        ..Style::default()
    };
    assert!(fill(&mut doc, top, &Paint::Colour(RED), keep));
    assert_eq!(px(&doc, top, 5, 5), [255, 0, 0, 128]);
    assert_eq!(px(&doc, top, 50, 50)[3], 0);
    // Without it the whole layer is filled.
    assert!(fill(&mut doc, top, &Paint::Colour(RED), Style::default()));
    assert_eq!(px(&doc, top, 50, 50), RED);
}

#[test]
fn fill_with_a_pattern_or_another_state() {
    let (mut doc, _, top) = picture();
    let pixels = vec![RED, [0, 0, 255, 255], [0, 0, 255, 255], RED];
    let tile = Pattern::new(1, "Check", 2, 2, pixels).unwrap();
    select(&mut doc, IRect::new(0, 0, 4, 4));
    assert!(fill(
        &mut doc,
        top,
        &Paint::Pattern(&tile),
        Style::default()
    ));
    assert_eq!(
        (px(&doc, top, 0, 0), px(&doc, top, 1, 0)),
        (RED, [0, 0, 255, 255])
    );
    assert_eq!(px(&doc, top, 3, 3), RED);
    // History: the layer as it was before the pattern.
    let (earlier, _, _) = picture();
    let before = earlier.layer(top).unwrap().clone();
    assert!(fill(
        &mut doc,
        top,
        &Paint::State(&before),
        Style::default()
    ));
    assert_eq!(px(&doc, top, 0, 0)[3], 0);
}

#[test]
fn stroke_inside_center_and_outside() {
    for (location, painted, untouched) in [
        (Location::Inside, [100, 103], [99, 104]),
        (Location::Outside, [96, 99], [95, 100]),
        (Location::Center, [98, 101], [97, 102]),
    ] {
        let (mut doc, _, top) = picture();
        select(&mut doc, IRect::new(100, 100, 200, 200));
        assert!(stroke(&mut doc, top, RED, 4.0, location, Style::default()));
        for x in painted {
            assert_eq!(px(&doc, top, x, 200), RED, "{location:?} at {x}");
        }
        for x in untouched {
            assert_eq!(px(&doc, top, x, 200)[3], 0, "{location:?} at {x}");
        }
    }
}

#[test]
fn stroke_needs_a_selection_and_stays_on_the_canvas() {
    let (mut doc, _, top) = picture();
    assert!(!stroke(
        &mut doc,
        top,
        RED,
        3.0,
        Location::Inside,
        Style::default()
    ));
    select(&mut doc, IRect::new(0, 0, 600, 400));
    // Outside a whole-canvas selection there is no room on the canvas.
    stroke(&mut doc, top, RED, 3.0, Location::Outside, Style::default());
    assert_eq!(px(&doc, top, -2, 10)[3], 0, "nothing off the canvas");
    assert!(stroke(
        &mut doc,
        top,
        RED,
        3.0,
        Location::Inside,
        Style::default()
    ));
    assert_eq!((px(&doc, top, 0, 200), px(&doc, top, 2, 200)), (RED, RED));
    assert_eq!(px(&doc, top, 3, 200)[3], 0);
}

#[test]
fn history_knows_when_a_step_only_painted_one_layer() {
    use photogon_core::history::History;
    let (mut doc, grey, top) = picture();
    let mut history = History::default();
    let before = doc.clone();
    fill(&mut doc, grey, &Paint::Colour(RED), Style::default());
    history.commit("Fill", &before, &doc);
    assert_eq!(history.last_pixel_layer(), Some(grey));
    let before = doc.clone();
    doc.layer_mut(top).unwrap().props.opacity = 0.5;
    history.commit("Layer opacity", &before, &doc);
    assert_eq!(history.last_pixel_layer(), None);
}

#[test]
fn fade_mixes_before_and_after() {
    use photogon_core::select::fill_with::fade;
    let (mut doc, grey, _) = picture();
    let before = doc.layer(grey).unwrap().clone();
    let mut after = before.clone();
    after.write_canvas8(IRect::new(0, 0, 1, 1), &[[0, 0, 0, 255]]);
    let rect = IRect::new(0, 0, 1, 1);
    let mut faded = |much: f32, mode: BlendMode| {
        fade(&mut doc, grey, (&before, &after), rect, (much, mode));
        doc.layer(grey).unwrap().pixel8(0, 0)[0]
    };
    assert!(faded(0.5, BlendMode::Normal).abs_diff(64) <= 2);
    assert!(faded(1.0, BlendMode::Screen).abs_diff(128) <= 2);
}
