//! Dynamic Text and paragraph boxes that size their text.

#![allow(clippy::unwrap_used)]

use photogon_core::doc::{CharStyle, DynamicShape, LineSide, TextSpec};
use photogon_core::text::{FontLibrary, TextLine};

fn text(words: &str) -> TextSpec {
    TextSpec {
        text: words.into(),
        size: 40.0,
        ..TextSpec::default()
    }
}

fn dynamic(fonts: &mut FontLibrary, words: &str, shape: DynamicShape) -> TextSpec {
    let mut spec = text(words);
    let width = fonts.straight_width(&spec);
    spec.make_dynamic(shape, width, (0.0, 0.0));
    fonts.fit(&mut spec);
    spec
}

#[test]
fn text_fills_its_line_whatever_it_says() {
    let mut fonts = FontLibrary::new(Vec::new());
    for shape in DynamicShape::ALL {
        let mut spec = dynamic(&mut fonts, "Hello there", shape);
        let room = TextLine::of(&spec).unwrap().total();
        assert!(
            (25.0..45.0).contains(&spec.size),
            "{shape:?}: {}",
            spec.size
        );
        let first = spec.size;
        spec.text = "Hello there, twice as long".into();
        fonts.fit(&mut spec);
        assert!(spec.size < first * 0.7, "{shape:?} got smaller");
        let width = fonts.straight_width(&spec);
        let most = room - width;
        assert!(
            (-0.5..room * 0.05).contains(&most),
            "{shape:?}: {most} left"
        );
    }
}

#[test]
fn a_part_of_the_line_makes_smaller_text() {
    let mut fonts = FontLibrary::new(Vec::new());
    let mut spec = dynamic(&mut fonts, "Around", DynamicShape::Circle);
    let whole = spec.size;
    spec.dynamic_mut().unwrap().span = [0.25, 0.75];
    fonts.fit(&mut spec);
    assert!(
        (spec.size / whole - 0.5).abs() < 0.08,
        "{} {whole}",
        spec.size
    );
    // A smaller letter keeps its share.
    spec.style_range(
        0..1,
        &CharStyle {
            size: Some(spec.size / 2.0),
            ..CharStyle::default()
        },
    );
    fonts.fit(&mut spec);
    let small = spec.style_at(0).size.unwrap();
    assert!((small / spec.size - 0.5).abs() < 0.01);
}

#[test]
fn a_circle_has_its_text_outside_above_and_inside_below() {
    let mut fonts = FontLibrary::new(Vec::new());
    let mut spec = dynamic(&mut fonts, "ROUND AND ROUND", DynamicShape::Circle);
    let radius = |fonts: &mut FontLibrary, s: &TextSpec| {
        let b = fonts.render(s).content_bounds();
        f64::from(b.w.max(b.h)) / 2.0
    };
    let line = f64::from(TextLine::of(&spec).unwrap().total()) / std::f64::consts::TAU;
    let above = radius(&mut fonts, &spec);
    spec.dynamic_mut().unwrap().side = LineSide::Below;
    let below = radius(&mut fonts, &spec);
    assert!(above > line * 1.1, "{above} outside {line}");
    assert!(below < line * 1.05, "{below} inside {line}");
}

#[test]
fn text_in_a_box_grows_and_shrinks_to_fit() {
    let mut fonts = FontLibrary::new(Vec::new());
    let mut spec = text("Some words in a box");
    spec.box_width = Some(300.0);
    spec.box_span = Some([-34.0, 166.0]);
    spec.fit_box = true;
    fonts.fit(&mut spec);
    let first = spec.size;
    assert!(first > 45.0, "{first}");
    assert!(!fonts.layout(&spec).overflows());
    spec.text = "Some words in a box, and then a good many more of them ".repeat(3);
    fonts.fit(&mut spec);
    assert!(spec.size < first / 2.0);
    assert!(!fonts.layout(&spec).overflows(), "all of it shows");
}
