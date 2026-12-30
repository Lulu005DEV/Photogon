//! Drawing text: underline and strikethrough bars, mixed sizes and colours,
//! and odd input.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use photogon_core::doc::{CharStyle, TextSpec};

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
fn underline_and_strikethrough_make_bars() {
    let mut f = common::fonts();
    let mut spec = TextSpec {
        box_width: None,
        ..boxed(0.0)
    };
    spec.text = "Line under".into();
    assert!(f.layout(&spec).bars.is_empty());
    spec.style_range(
        0..4,
        &CharStyle {
            underline: Some(true),
            ..CharStyle::default()
        },
    );
    let layout = f.layout(&spec);
    assert_eq!(layout.bars.len(), 1);
    let bar = &layout.bars[0];
    assert!(
        bar.y > 0.0 && bar.x1 > bar.x0 + 20.0,
        "below the baseline: {}",
        bar.y
    );
    spec.runs.clear();
    spec.style_range(
        0..4,
        &CharStyle {
            strike: Some(true),
            ..CharStyle::default()
        },
    );
    assert!(
        f.layout(&spec).bars[0].y < 0.0,
        "strike sits above the baseline"
    );
}

#[test]
fn mixed_sizes_set_the_line_spacing() {
    let mut f = common::fonts();
    let mut spec = TextSpec {
        box_width: None,
        ..boxed(0.0)
    };
    spec.text = "small\nbig".into();
    let even = f.layout(&spec);
    spec.style_range(
        6..9,
        &CharStyle {
            size: Some(60.0),
            ..CharStyle::default()
        },
    );
    let mixed = f.layout(&spec);
    assert!(mixed.lines[1].baseline > even.lines[1].baseline + 30.0);
}

#[test]
fn rendering_draws_each_run_in_its_colour() {
    let mut f = common::fonts();
    let mut spec = boxed(300.0);
    spec.text = "Red and Blue".into();
    spec.transform = [1.0, 0.0, 0.0, 1.0, 10.0, 40.0];
    spec.style_range(
        0..3,
        &CharStyle {
            color: Some([255, 0, 0, 255]),
            ..CharStyle::default()
        },
    );
    spec.style_range(
        8..12,
        &CharStyle {
            color: Some([0, 0, 255, 255]),
            ..CharStyle::default()
        },
    );
    let plane = f.render(&spec);
    let b = plane.alpha_bounds();
    assert!(b.w > 80 && b.h > 10);
    let mut seen = [false; 3];
    for y in b.y..b.bottom() {
        for x in b.x..b.right() {
            let p = plane.get(x, y);
            if p[3] == 255 {
                seen[0] |= p[0] == 255 && p[2] == 0;
                seen[1] |= p[2] == 255 && p[0] == 0;
                seen[2] |= p[0] == 0 && p[1] == 0 && p[2] == 0;
            }
        }
    }
    assert_eq!(seen, [true, true, true], "red, blue and the black middle");
}

#[test]
fn empty_and_odd_text_does_not_panic() {
    let mut f = common::fonts();
    for text in ["", "\n\n", " ", "a\n", "\u{1f600} \u{5e}\u{5d0}\u{5d1}"] {
        let spec = TextSpec {
            text: text.into(),
            ..boxed(100.0)
        };
        let layout = f.layout(&spec);
        assert!(!layout.lines.is_empty(), "{text:?}");
        let _ = f.render(&spec);
    }
}
