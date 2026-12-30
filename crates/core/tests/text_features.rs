//! OpenType switches on a part of a text only.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use photogon_core::doc::{CharStyle, StyleRun, TextSpec};
use photogon_core::text::FontLibrary;

mod common;

fn ends(fonts: &mut FontLibrary, off: Option<std::ops::Range<usize>>) -> f32 {
    let mut spec = TextSpec {
        text: "AVAVAVAV".into(),
        size: 100.0,
        ..TextSpec::default()
    };
    if let Some(off) = off {
        let style = CharStyle {
            features: Some(vec!["-kern".into()]),
            ..CharStyle::default()
        };
        let plain = |len| StyleRun {
            len,
            style: CharStyle::default(),
        };
        let own = StyleRun {
            len: off.len(),
            style,
        };
        spec.runs = vec![plain(off.start), own, plain(8 - off.end)];
    }
    fonts.layout(&spec).lines[0].x1
}

#[test]
fn a_switch_on_some_letters_works_on_those_letters() {
    let mut fonts = common::fonts();
    let kerned = ends(&mut fonts, None);
    let loose = ends(&mut fonts, Some(0..8));
    let some = ends(&mut fonts, Some(2..6));
    assert!(
        loose > kerned + 10.0,
        "the font has no kerning: {loose} {kerned}"
    );
    // Three pairs inside and the two at the borders are not kerned.
    let part = (some - kerned) / (loose - kerned);
    assert!((part - 5.0 / 7.0).abs() < 0.02, "{part}");
}
