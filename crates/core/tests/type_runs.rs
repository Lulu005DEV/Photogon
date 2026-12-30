//! Style runs and paragraph settings follow the characters through edits.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use photogon_core::doc::{CharStyle, ParaStyle, TextAlign, TextSpec};

fn red() -> CharStyle {
    CharStyle {
        color: Some([255, 0, 0, 255]),
        ..CharStyle::default()
    }
}

fn spec(text: &str) -> TextSpec {
    TextSpec {
        text: text.into(),
        ..TextSpec::default()
    }
}

#[test]
fn styling_a_range_splits_and_rejoins_runs() {
    let mut s = spec("hello world");
    s.style_range(0..5, &red());
    assert_eq!(s.runs.len(), 2);
    assert_eq!(s.runs[0].len, 5);
    assert_eq!(s.style_at(2).color, Some([255, 0, 0, 255]));
    assert_eq!(s.style_at(7).color, None);
    // Painting the rest the same way leaves one run, which is the same as
    // having none once it covers everything.
    s.style_range(5..11, &red());
    assert_eq!(s.runs.len(), 1);
    assert_eq!(s.style_at(10).color, Some([255, 0, 0, 255]));
}

#[test]
fn typing_takes_the_style_before_it() {
    let mut s = spec("ab");
    s.style_range(0..1, &red());
    s.replace(1..1, "XY");
    assert_eq!(s.text, "aXYb");
    assert_eq!(s.style_at(0).color, Some([255, 0, 0, 255]));
    assert_eq!(
        s.style_at(1).color,
        Some([255, 0, 0, 255]),
        "typed after red"
    );
    assert_eq!(s.style_at(2).color, Some([255, 0, 0, 255]));
    assert_eq!(s.style_at(3).color, None, "the plain b is untouched");
    let covered: usize = s.runs.iter().map(|r| r.len).sum();
    assert_eq!(covered, 4);
}

#[test]
fn deleting_keeps_runs_in_step() {
    let mut s = spec("abcdef");
    s.style_range(2..4, &red());
    s.replace(1..3, "");
    assert_eq!(s.text, "adef");
    assert_eq!(s.style_at(1).color, Some([255, 0, 0, 255]), "d was red");
    assert_eq!(s.style_at(0).color, None);
    assert_eq!(s.style_at(2).color, None);
    let covered: usize = s.runs.iter().map(|r| r.len).sum();
    assert_eq!(covered, 4);
    s.replace(0..4, "");
    assert!(s.runs.is_empty(), "no text, no runs");
}

#[test]
fn replacing_counts_characters_not_bytes() {
    let mut s = spec("a\u{e9}\u{1f600}z");
    s.style_range(1..3, &red());
    s.replace(2..3, "x");
    assert_eq!(s.text, "a\u{e9}xz");
    assert_eq!(s.char_count(), 4);
    assert_eq!(s.style_at(2).color, Some([255, 0, 0, 255]));
    assert_eq!(s.style_at(3).color, None);
}

#[test]
fn paragraph_settings_follow_line_breaks() {
    let mut s = spec("one\ntwo\nthree");
    s.set_para(1, |p| p.indent_left = 20.0);
    assert_eq!(s.paras.len(), 2);
    assert_eq!(s.paragraph_count(), 3);
    assert_eq!(s.paragraph_range(1), 4..7);
    // A new break inside paragraph 1 copies its settings to the new paragraph.
    s.replace(5..5, "\n");
    assert_eq!(s.paragraph_count(), 4);
    assert_eq!(s.para_style(1).indent_left, 20.0);
    assert_eq!(s.para_style(2).indent_left, 20.0);
    assert_eq!(s.para_style(3).indent_left, 0.0);
    // Joining paragraphs 1 and 2 again keeps the first one's settings.
    s.replace(5..6, "");
    assert_eq!(s.paragraph_count(), 3);
    assert_eq!(s.para_style(1).indent_left, 20.0);
    assert_eq!(s.para_style(2), ParaStyle::default());
}

#[test]
fn layer_alignment_is_the_default_for_paragraphs() {
    let mut s = spec("a\nb");
    s.align = TextAlign::Right;
    s.set_para(1, |p| p.align = Some(TextAlign::Center));
    assert_eq!(s.para_style(0).align, None);
    assert_eq!(s.para_style(1).align, Some(TextAlign::Center));
}

#[test]
fn files_from_before_runs_still_load() {
    // A 0.1.0 text description has none of the new fields.
    let old = r#"{"text":"Hi","family":"","size":48.0,"color":[0,0,0,255],"bold":false,
        "italic":false,"align":"Left","leading":1.2,"tracking":0.0,
        "transform":[1.0,0.0,0.0,1.0,0.0,0.0]}"#;
    let s: TextSpec = serde_json::from_str(old).expect("old description loads");
    assert!(s.runs.is_empty() && s.paras.is_empty() && s.box_width.is_none());
    let mut rich = spec("Hi there");
    rich.style_range(0..2, &red());
    rich.box_width = Some(300.0);
    rich.set_para(0, |p| p.indent_first = 12.0);
    let json = serde_json::to_string(&rich).expect("saves");
    let back: TextSpec = serde_json::from_str(&json).expect("loads");
    assert_eq!(back, rich);
}

#[test]
fn filled_at_shows_what_is_in_force() {
    let mut s = spec("abcd");
    s.size = 30.0;
    s.style_range(
        2..4,
        &CharStyle {
            size: Some(12.0),
            kerning: Some(40.0),
            ..CharStyle::default()
        },
    );
    assert_eq!(s.filled_at(0).size, Some(30.0));
    assert_eq!(s.filled_at(3).size, Some(12.0));
    assert_eq!(s.filled_at(3).kerning, Some(40.0));
    assert_eq!(s.filled_at(0).kerning, Some(0.0));
    assert_eq!(s.filled_at(0).h_scale, Some(1.0));
}

#[test]
fn a_whole_layer_setting_replaces_runs_that_overrode_it() {
    let mut s = spec("abcd");
    s.style_range(
        1..3,
        &CharStyle {
            size: Some(50.0),
            underline: Some(true),
            ..CharStyle::default()
        },
    );
    s.style_all(&CharStyle {
        size: Some(20.0),
        strike: Some(true),
        ..CharStyle::default()
    });
    assert_eq!(s.size, 20.0, "the layer's own size changed");
    for i in 0..4 {
        let f = s.filled_at(i);
        assert_eq!(f.size, Some(20.0), "no run keeps its old size at {i}");
        assert_eq!(f.strike, Some(true));
    }
    assert_eq!(s.filled_at(1).underline, Some(true), "other settings stay");
    assert_eq!(s.filled_at(0).underline, Some(false));
}
