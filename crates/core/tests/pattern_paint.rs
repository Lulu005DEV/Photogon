//! Patterns in the bucket and the pattern stamp, and the library helpers.

#![allow(clippy::unwrap_used)]

use photogon_core::Document;
use photogon_core::blend::BlendMode;
use photogon_core::color::WHITE;
use photogon_core::fill::Pattern;
use photogon_core::paint::fill::{FloodSettings, Pour, PourHow, pour_with};
use photogon_core::paint::{BrushSettings, CloneSource, Stroke, StrokeMode};

fn px(d: &Document, x: i32, y: i32) -> [u8; 4] {
    d.active_layer().unwrap().pixels.get8(x, y)
}

fn tile(name: &str, w: u32, h: u32, pixels: Vec<[u8; 4]>) -> Pattern {
    Pattern::new(1, name, w, h, pixels).unwrap()
}

fn bw() -> Pattern {
    tile("bw", 2, 1, vec![[0, 0, 0, 255], [255, 255, 255, 255]])
}

fn whole(opacity: f32, blend: BlendMode) -> PourHow {
    PourHow {
        opacity,
        blend,
        anti_alias: false,
    }
}

#[test]
fn the_bucket_pours_a_pattern_that_repeats_and_scales() {
    let mut doc = Document::new(16, 4, Some([200, 100, 50, 255]));
    let id = doc.active.unwrap();
    let all = FloodSettings {
        tolerance: 255,
        ..FloodSettings::default()
    };
    let what = Pour::Pattern(bw(), 100.0, (0, 0));
    assert!(pour_with(
        &mut doc,
        id,
        (5, 2),
        &what,
        whole(1.0, BlendMode::Normal),
        all
    ));
    let row: Vec<u8> = (0..6).map(|x| px(&doc, x, 1)[0]).collect();
    assert_eq!(row, [0, 255, 0, 255, 0, 255]);
    let big = Pour::Pattern(bw(), 200.0, (0, 0));
    assert!(pour_with(
        &mut doc,
        id,
        (5, 2),
        &big,
        whole(1.0, BlendMode::Normal),
        all
    ));
    let row: Vec<u8> = (0..8).map(|x| px(&doc, x, 1)[0]).collect();
    // Every other pixel lies between two of the pattern's.
    assert_eq!(row, [0, 128, 255, 128, 0, 128, 255, 128]);
    let moved = Pour::Pattern(bw(), 100.0, (1, 0));
    assert!(pour_with(
        &mut doc,
        id,
        (5, 2),
        &moved,
        whole(1.0, BlendMode::Normal),
        all
    ));
    assert_eq!(px(&doc, 0, 1)[0], 255, "shifted one pixel to the right");
}

#[test]
fn a_pattern_fill_honours_opacity_and_blend_mode() {
    let all = FloodSettings {
        tolerance: 255,
        ..FloodSettings::default()
    };
    let grey = tile("g", 1, 1, vec![[128, 128, 128, 255]]);
    let mut doc = Document::new(8, 8, Some([200, 100, 50, 255]));
    let id = doc.active.unwrap();
    let what = Pour::Pattern(grey.clone(), 100.0, (0, 0));
    assert!(pour_with(
        &mut doc,
        id,
        (1, 1),
        &what,
        whole(1.0, BlendMode::Multiply),
        all
    ));
    let p = px(&doc, 3, 3);
    assert!(
        p[0].abs_diff(100) <= 2 && p[1].abs_diff(50) <= 2 && p[2].abs_diff(25) <= 2,
        "{p:?}"
    );

    let mut doc = Document::new(8, 8, Some([200, 100, 50, 255]));
    let id = doc.active.unwrap();
    assert!(pour_with(
        &mut doc,
        id,
        (1, 1),
        &what,
        whole(0.5, BlendMode::Normal),
        all
    ));
    let p = px(&doc, 3, 3);
    assert!(
        p[0].abs_diff(164) <= 2,
        "half way between 200 and 128: {p:?}"
    );
}

#[test]
fn a_library_pattern_is_stored_in_a_document_once() {
    let mut doc = Document::new(4, 4, Some(WHITE));
    let mut library = bw();
    library.id = 0;
    let first = doc.use_pattern(&library).unwrap();
    let again = doc.use_pattern(&library).unwrap();
    assert_eq!(first, again);
    assert_eq!(doc.extras.patterns.len(), 1);
    let other = tile("other", 1, 1, vec![[9, 9, 9, 255]]);
    assert_ne!(doc.use_pattern(&other).unwrap(), first);
    assert_eq!(doc.extras.patterns.len(), 2);
}

fn stamped(phase: (i32, i32)) -> Document {
    let mut doc = Document::new(60, 30, Some(WHITE));
    let id = doc.active.unwrap();
    let brush = BrushSettings {
        size: 20.0,
        hardness: 1.0,
        ..BrushSettings::default()
    };
    let source = CloneSource::pattern(bw(), 100.0, phase);
    let mut stroke = Stroke::begin(
        &mut doc,
        id,
        StrokeMode::Clone(Box::new(source)),
        brush,
        (20.0, 15.0),
    )
    .unwrap();
    stroke.line_to(&mut doc, (40.0, 15.0));
    stroke.finish(&mut doc);
    doc
}

#[test]
fn the_pattern_stamp_paints_the_pattern_only_under_the_brush() {
    let doc = stamped((0, 0));
    assert_eq!(px(&doc, 2, 15), WHITE, "outside the stroke");
    assert_eq!(px(&doc, 30, 2), WHITE, "above the stroke");
    assert_eq!(
        px(&doc, 30, 15),
        [0, 0, 0, 255],
        "an even column of the tile"
    );
    assert_eq!(px(&doc, 31, 15), WHITE, "an odd column");
    let shifted = stamped((1, 0));
    assert_eq!(
        px(&shifted, 30, 15),
        WHITE,
        "the start of the pattern moved by one"
    );
    assert_eq!(px(&shifted, 31, 15), [0, 0, 0, 255]);
}
