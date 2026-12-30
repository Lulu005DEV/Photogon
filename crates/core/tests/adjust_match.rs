//! Match Color (basic) as an adjustment.

#![allow(clippy::unwrap_used)]

use photogon_core::Document;
use photogon_core::adjust::{self, Adjustment, Matched, Stats};

fn picture(c: [u8; 3]) -> Document {
    Document::new(40, 40, Some([c[0], c[1], c[2], 255]))
}

fn px(d: &Document) -> [u8; 4] {
    d.active_layer().unwrap().pixels.get8(5, 5)
}

#[test]
fn matching_a_blue_picture_moves_a_grey_one_towards_blue() {
    let source = picture([60, 90, 200]);
    let mut target = picture([120, 120, 120]);
    let pixels = |d: &Document| d.active_layer().unwrap().read_canvas(d.canvas());
    let (s, t) = (
        adjust::stats_of(&pixels(&source)),
        adjust::stats_of(&pixels(&target)),
    );
    let id = target.active.unwrap();
    let matched = Matched {
        source: s,
        target: t,
        luminance: 100,
        intensity: 100,
        fade: 0,
        neutralize: false,
    };
    assert!(adjust::apply_to_layer(
        &mut target,
        id,
        &Adjustment::MatchColor(matched)
    ));
    let p = px(&target);
    assert!(p[2] > p[0] + 40, "bluer: {p:?}");
}

#[test]
fn a_picture_with_no_pixels_has_flat_stats_and_the_adjustment_round_trips() {
    assert_eq!(adjust::stats_of(&[]), Stats::FLAT);
    let a = Adjustment::MatchColor(Matched {
        source: Stats::FLAT,
        target: Stats::FLAT,
        luminance: 80,
        intensity: 120,
        fade: 10,
        neutralize: true,
    });
    let json = serde_json::to_string(&a).unwrap();
    assert_eq!(serde_json::from_str::<Adjustment>(&json).unwrap(), a);
}
