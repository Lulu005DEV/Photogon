//! Font styles, faux bold and italic, leading, kerning and edge smoothing.
#![allow(clippy::unwrap_used)]

use photogon_core::doc::{AntiAlias, AutoKern, CharStyle, TextSpec};
use photogon_core::text::{FontLibrary, names};

fn lib() -> FontLibrary {
    FontLibrary::new(Vec::new())
}

fn spec(text: &str, family: &str) -> TextSpec {
    TextSpec {
        text: text.into(),
        family: family.into(),
        size: 100.0,
        ..TextSpec::default()
    }
}

/// Opaque-equivalent pixels of a rendering.
fn ink(l: &mut FontLibrary, s: &TextSpec) -> f64 {
    let sample = l.render(s);
    let mut sum = 0.0;
    for c in sample.coords() {
        for y in c.y * 256..(c.y + 1) * 256 {
            for x in c.x * 256..(c.x + 1) * 256 {
                sum += f64::from(sample.get(x, y)[3]) / 255.0;
            }
        }
    }
    sum
}

/// A family with one upright face, and one with many.
fn one_and_many() -> Option<(&'static str, &'static str)> {
    (names::has_family("Anton") && names::has_family("Fira Sans")).then_some(("Anton", "Fira Sans"))
}

#[test]
fn a_family_lists_its_styles_and_each_one_draws_differently() {
    let mut l = lib();
    let Some((_, many)) = one_and_many() else {
        return;
    };
    let styles = names::styles(many);
    assert!(styles.contains(&"Regular".to_owned()), "{styles:?}");
    assert!(styles.contains(&"Light".to_owned()), "{styles:?}");
    assert!(styles.contains(&"Bold Italic".to_owned()), "{styles:?}");
    let mut s = spec("nnn", many);
    let mut last = 0.0;
    for face in ["Light", "Regular", "SemiBold", "Black"] {
        s.face = face.into();
        let now = ink(&mut l, &s);
        assert!(now > last * 1.03, "{face} is heavier: {last} then {now}");
        last = now;
    }
}

#[test]
fn a_font_without_a_bold_face_is_thickened_and_slanted() {
    let mut l = lib();
    let Some((one, _)) = one_and_many() else {
        return;
    };
    let plain = spec("HIH", one);
    let bold = TextSpec {
        bold: true,
        ..plain.clone()
    };
    let c = names::face(one, "", true, true).unwrap();
    assert!(c.faux_bold && c.faux_italic);
    let (a, b) = (ink(&mut l, &plain), ink(&mut l, &bold));
    assert!(b > a * 1.05 && b < a * 1.6, "{a} {b}");
    let slanted = TextSpec {
        italic: true,
        ..plain.clone()
    };
    let wide = |l: &mut FontLibrary, s: &TextSpec| {
        let path = l.outline(s);
        kurbo::Shape::bounding_box(&path).width()
    };
    let (w0, w1) = (wide(&mut l, &plain), wide(&mut l, &slanted));
    assert!(w1 > w0 + 10.0, "leans: {w0} {w1}");
    assert!((ink(&mut l, &slanted) / a - 1.0).abs() < 0.03);
}

#[test]
fn a_set_leading_beats_the_automatic_one_line_by_line() {
    let mut l = lib();
    let mut s = spec("a\nb\nc", "");
    let base = |l: &mut FontLibrary, s: &TextSpec| -> Vec<f32> {
        l.layout(s)
            .lines
            .iter()
            .map(|x| x.baseline.round())
            .collect()
    };
    assert_eq!(base(&mut l, &s), [0.0, 120.0, 240.0]);
    s.style_range(
        2..3,
        &CharStyle {
            leading: Some(70.0),
            ..CharStyle::default()
        },
    );
    assert_eq!(base(&mut l, &s), [0.0, 70.0, 190.0]);
    s.style_all(&CharStyle {
        leading: Some(0.0),
        ..CharStyle::default()
    });
    assert_eq!(base(&mut l, &s), [0.0, 120.0, 240.0]);
}

#[test]
fn optical_kerning_tucks_an_open_pair_in_and_off_ignores_the_font() {
    let mut l = lib();
    let width = |l: &mut FontLibrary, k: AutoKern, text: &str| {
        let mut s = spec(text, "Fira Sans");
        s.style_all(&CharStyle {
            auto_kern: Some(k),
            ..CharStyle::default()
        });
        l.layout(&s).lines[0].x1
    };
    if one_and_many().is_none() {
        return;
    }
    let off = width(&mut l, AutoKern::Off, "AVAV");
    let optical = width(&mut l, AutoKern::Optical, "AVAV");
    let metrics = width(&mut l, AutoKern::Metrics, "AVAV");
    assert!(metrics < off, "the font has pairs: {metrics} {off}");
    assert!(optical < off - 5.0, "{optical} {off}");
    let straight = width(&mut l, AutoKern::Optical, "HHHH");
    let plain = width(&mut l, AutoKern::Off, "HHHH");
    assert!((straight / plain - 1.0).abs() < 0.12, "{straight} {plain}");
}

#[test]
fn smoothing_changes_only_the_edges() {
    let mut l = lib();
    let mut s = spec("O", "");
    let mut partial = Vec::new();
    for mode in [AntiAlias::None, AntiAlias::Sharp, AntiAlias::Smooth] {
        s.anti_alias = mode;
        let p = l.render(&s);
        let mut n = 0;
        for y in -120..40 {
            for x in -10..120 {
                n += usize::from(!matches!(p.get(x, y)[3], 0 | 255));
            }
        }
        partial.push(n);
    }
    assert_eq!(partial[0], 0, "None has no soft pixels");
    // Photoshop looks at the same points for both; Sharp only has a step less.
    assert!(partial[1] > 0 && partial[1] == partial[2], "{partial:?}");
}
