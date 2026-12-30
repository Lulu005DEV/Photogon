//! Character options in text layout and drawing: tracking, kerning, scale,
//! caps, scripts, underline, mixed sizes and colours.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use photogon_core::doc::{Caps, CharStyle, Script, TextSpec};

const SENTENCE: &str = "The quick brown fox jumps over the lazy dog and keeps running";

fn boxed(width: f32) -> TextSpec {
    TextSpec {
        text: SENTENCE.into(),
        family: "Outfit".into(),
        size: 24.0,
        box_width: Some(width),
        ..TextSpec::default()
    }
}

#[test]
fn tracking_and_kerning_widen_text() {
    let mut f = common::fonts();
    let mut spec = TextSpec {
        box_width: None,
        ..boxed(0.0)
    };
    spec.text = "Spacing".into();
    let base = f.layout(&spec).lines[0].x1;
    spec.tracking = 100.0;
    let tracked = f.layout(&spec).lines[0].x1;
    assert!(
        (tracked - base - 7.0 * 2.4).abs() < 0.6,
        "7 letters x 0.1 em: {base} -> {tracked}"
    );
    spec.tracking = 0.0;
    spec.style_range(
        3..4,
        &CharStyle {
            kerning: Some(500.0),
            ..CharStyle::default()
        },
    );
    let kerned = f.layout(&spec).lines[0].x1;
    assert!(
        (kerned - base - 12.0).abs() < 0.6,
        "half an em before one letter"
    );
}

#[test]
fn scale_caps_and_scripts_change_the_glyphs() {
    let mut f = common::fonts();
    let mut spec = TextSpec {
        box_width: None,
        ..boxed(0.0)
    };
    spec.text = "Scaled".into();
    let base = f.layout(&spec);
    let w = base.lines[0].x1;
    spec.style_range(
        0..6,
        &CharStyle {
            h_scale: Some(2.0),
            ..CharStyle::default()
        },
    );
    assert!(
        (f.layout(&spec).lines[0].x1 / w - 2.0).abs() < 0.02,
        "twice as wide"
    );
    spec.runs.clear();
    spec.style_range(
        0..6,
        &CharStyle {
            v_scale: Some(0.5),
            ..CharStyle::default()
        },
    );
    let squat = f.layout(&spec);
    assert!(
        (squat.lines[0].x1 - w).abs() < 0.01,
        "height scale leaves the width"
    );
    assert_eq!(squat.glyphs[0].sy, 0.5);

    spec.runs.clear();
    spec.text = "abc".into();
    let small = f.layout(&spec);
    spec.style_range(
        0..3,
        &CharStyle {
            caps: Some(Caps::All),
            ..CharStyle::default()
        },
    );
    let caps = f.layout(&spec);
    assert_ne!(
        small.glyphs[0].key.glyph_id, caps.glyphs[0].key.glyph_id,
        "A, not a"
    );
    assert!(caps.lines[0].x1 > small.lines[0].x1, "capitals are wider");
    spec.runs.clear();
    spec.style_range(
        0..3,
        &CharStyle {
            caps: Some(Caps::Small),
            ..CharStyle::default()
        },
    );
    let sc = f.layout(&spec);
    assert!(
        sc.lines[0].x1 < caps.lines[0].x1,
        "small capitals are smaller than capitals"
    );

    spec.runs.clear();
    spec.text = "x2".into();
    spec.style_range(
        1..2,
        &CharStyle {
            script: Some(Script::Super),
            ..CharStyle::default()
        },
    );
    let sup = f.layout(&spec);
    assert!(sup.glyphs[1].y < -5.0, "raised: {}", sup.glyphs[1].y);
    spec.runs.clear();
    spec.style_range(
        1..2,
        &CharStyle {
            script: Some(Script::Sub),
            ..CharStyle::default()
        },
    );
    let sub = f.layout(&spec);
    assert!(sub.glyphs[1].y > 5.0, "lowered: {}", sub.glyphs[1].y);
    spec.runs.clear();
    spec.style_range(
        1..2,
        &CharStyle {
            baseline: Some(10.0),
            ..CharStyle::default()
        },
    );
    assert!(
        (f.layout(&spec).glyphs[1].y + 10.0).abs() < 0.01,
        "baseline shift is in pixels"
    );
}
