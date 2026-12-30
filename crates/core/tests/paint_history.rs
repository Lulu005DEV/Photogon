//! History Brush (a clone from an earlier state) and the Art History Brush.

#![allow(clippy::unwrap_used)]

mod support_brush;

use photogon_core::Document;
use photogon_core::color::WHITE;
use photogon_core::paint::{
    ArtKind, ArtStroke, ArtStyle, BrushSettings, CloneSource, Pen, StrokeKit, StrokeMode,
};
use support_brush::{brush, draw_with};

const RED: [u8; 4] = [200, 30, 30, 255];
const BLUE: [u8; 4] = [30, 30, 200, 255];

fn px(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    doc.active_layer().unwrap().pixels.get8(x, y)
}

fn filled(colour: [u8; 4]) -> Document {
    let mut doc = Document::new(80, 40, Some(WHITE));
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..40 {
        for x in 0..80 {
            layer.pixels.set8(x, y, colour);
        }
    }
    doc
}

#[test]
fn painting_from_an_earlier_state_brings_it_back_only_where_you_paint() {
    let mut doc = filled(RED);
    let before = doc.clone();
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..40 {
        for x in 0..80 {
            layer.pixels.set8(x, y, BLUE);
        }
    }
    let source = CloneSource::layer(&before, id, (0, 0)).unwrap();
    draw_with(
        &mut doc,
        id,
        brush(14.0),
        StrokeKit::default(),
        StrokeMode::Clone(Box::new(source)),
        &[(10.0, 20.0), (40.0, 20.0)],
    );
    assert_eq!(
        px(&doc, 25, 20),
        RED,
        "the old red is back under the stroke"
    );
    assert_eq!(
        px(&doc, 25, 2),
        BLUE,
        "away from the stroke nothing changed"
    );
    assert_eq!(px(&doc, 70, 20), BLUE);
}

fn art(doc: &mut Document, source: &Document, seed: u32) {
    let id = doc.active.unwrap();
    let from = CloneSource::image(source, (0, 0));
    let style = ArtStyle {
        kind: ArtKind::TightShort,
        area: 20.0,
        tolerance: 0.0,
    };
    let settings = BrushSettings {
        seed,
        opacity: 1.0,
        ..brush(6.0)
    };
    let kit = StrokeKit::default();
    let mut stroke = ArtStroke::begin(doc, id, settings, kit, (from, style), (8.0, 20.0)).unwrap();
    stroke.line_to(doc, (72.0, 20.0), Pen::default());
    assert!(stroke.touched.w > 40, "daubs were laid along the stroke");
}

#[test]
fn the_art_history_brush_daubs_in_the_colours_of_the_source() {
    let mut source = filled(RED);
    let id = source.active.unwrap();
    let layer = source.layer_mut(id).unwrap();
    for y in 0..40 {
        for x in 40..80 {
            layer.pixels.set8(x, y, BLUE);
        }
    }
    let mut doc = filled(WHITE);
    art(&mut doc, &source, 3);
    let (mut red, mut blue, mut stray) = (0, 0, 0);
    for y in 0..40 {
        for x in 0..80 {
            let p = px(&doc, x, y);
            match p {
                p if p == WHITE => {}
                p if p == RED => red += 1,
                p if p == BLUE => blue += 1,
                _ => stray += 1,
            }
        }
    }
    assert!(red > 50 && blue > 50, "both colors appear: {red} {blue}");
    assert!(red < 80 * 40 && blue < 80 * 40);
    assert!(
        stray < red + blue,
        "edges are soft but the colors are the source's"
    );
    assert_eq!(
        px(&doc, 5, 2),
        WHITE,
        "far from the pointer nothing is painted"
    );
    assert!(px(&doc, 20, 20) != WHITE || px(&doc, 22, 18) != WHITE);
}

#[test]
fn the_same_seed_gives_the_same_daubs_and_another_seed_different_ones() {
    let source = filled(RED);
    let (mut a, mut b, mut c) = (filled(WHITE), filled(WHITE), filled(WHITE));
    art(&mut a, &source, 5);
    art(&mut b, &source, 5);
    art(&mut c, &source, 6);
    let pixels = |d: &Document| d.active_layer().unwrap().pixels.read_rect(d.canvas());
    assert_eq!(pixels(&a), pixels(&b));
    assert_ne!(pixels(&a), pixels(&c));
}

#[test]
fn a_locked_layer_refuses_the_art_history_brush() {
    let source = filled(RED);
    let mut doc = filled(WHITE);
    let id = doc.active.unwrap();
    doc.layer_mut(id).unwrap().props.locks.pixels = true;
    let from = CloneSource::image(&source, (0, 0));
    let style = ArtStyle {
        kind: ArtKind::Dab,
        area: 10.0,
        tolerance: 0.0,
    };
    assert!(
        ArtStroke::begin(
            &mut doc,
            id,
            brush(20.0),
            StrokeKit::default(),
            (from, style),
            (5.0, 5.0)
        )
        .is_none()
    );
}

/// How far the paint reaches above and below a stroke of one style, and how
/// much of it there is.
fn marks(kind: ArtKind, tolerance: f32, onto: [u8; 4]) -> usize {
    let source = filled(RED);
    let mut doc = filled(onto);
    let id = doc.active.unwrap();
    let from = CloneSource::image(&source, (0, 0));
    let style = ArtStyle {
        kind,
        area: 12.0,
        tolerance,
    };
    let settings = brush(3.0);
    let kit = StrokeKit::default();
    let at = (40.0, 20.0);
    ArtStroke::begin(&mut doc, id, settings, kit, (from, style), at).unwrap();
    let all = doc.active_layer().unwrap().pixels.read_rect(doc.canvas());
    let first = filled(onto);
    let before = first.active_layer().unwrap().pixels.read_rect(doc.canvas());
    all.iter().zip(&before).filter(|(a, b)| a != b).count()
}

#[test]
fn longer_styles_paint_more_and_places_like_the_source_are_skipped() {
    let (dab, short, long) = (
        marks(ArtKind::Dab, 0.0, WHITE),
        marks(ArtKind::TightShort, 0.0, WHITE),
        marks(ArtKind::TightLong, 0.0, WHITE),
    );
    assert!(
        dab > 0 && short > dab && long > short,
        "{dab} {short} {long}"
    );
    for (kind, name) in ArtKind::ALL {
        assert!(marks(kind, 0.0, WHITE) > 0, "{name}");
    }
    assert!(marks(ArtKind::TightShort, 0.3, WHITE) > 0);
    let near = [RED[0] - 9, RED[1] + 9, RED[2] + 9, 255];
    assert!(marks(ArtKind::TightShort, 0.0, near) > 0);
    assert_eq!(
        marks(ArtKind::TightShort, 0.3, near),
        0,
        "it is near enough"
    );
}

#[test]
fn an_impressionist_stamp_paints_daubs_of_single_colours() {
    let mut source = filled(RED);
    let id = source.active.unwrap();
    for y in 0..40 {
        for x in (0..80).step_by(2) {
            source.layer_mut(id).unwrap().pixels.set8(x, y, BLUE);
        }
    }
    let mut doc = filled(WHITE);
    let id = doc.active.unwrap();
    let kit = StrokeKit {
        daubs: Some(Box::new(CloneSource::image(&source, (0, 0)))),
        ..StrokeKit::default()
    };
    let settings = BrushSettings {
        spacing: 1.0,
        ..brush(10.0)
    };
    let mode = StrokeMode::Paint([0, 0, 0, 255]);
    let mut s =
        photogon_core::paint::Stroke::begin_with(&mut doc, id, mode, settings, kit, (10.0, 20.0))
            .unwrap();
    s.line_to(&mut doc, (70.0, 20.0));
    s.finish(&mut doc);
    let middles: Vec<_> = (1..7).map(|n| px(&doc, n * 10, 20)).collect();
    assert!(
        middles.iter().all(|c| *c == RED || *c == BLUE),
        "{middles:?}"
    );
    assert!(middles.contains(&RED) && middles.contains(&BLUE));
    assert_eq!(px(&doc, 11, 20), px(&doc, 9, 20), "no stripes in a daub");
}
