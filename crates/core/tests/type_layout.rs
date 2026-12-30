//! Text layout: wrapping, alignment, justification, indents and the
//! character options.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use photogon_core::doc::{TextAlign, TextSpec};
use photogon_core::text::Layout;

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

fn longest(layout: &Layout) -> f32 {
    layout.lines.iter().map(|l| l.x1).fold(0.0, f32::max)
}

#[test]
fn point_text_stays_on_one_line_per_paragraph() {
    let mut f = common::fonts();
    let spec = TextSpec {
        box_width: None,
        text: "one two\nthree four five".into(),
        ..boxed(0.0)
    };
    let layout = f.layout(&spec);
    assert_eq!(layout.lines.len(), 2);
    assert_eq!(
        layout.lines[0].baseline, 0.0,
        "first baseline is the origin"
    );
    assert!(layout.lines[1].baseline > 24.0, "second line is below");
}

#[test]
fn a_box_wraps_at_spaces_and_keeps_every_character() {
    let mut f = common::fonts();
    let layout = f.layout(&boxed(200.0));
    assert!(
        layout.lines.len() >= 3,
        "wrapped into {} lines",
        layout.lines.len()
    );
    assert!(longest(&layout) <= 200.5, "no line is wider than the box");
    let mut at = 0;
    for line in &layout.lines {
        assert_eq!(line.chars.start, at, "lines follow one another");
        at = line.chars.end;
        assert_eq!(line.carets.len(), line.chars.len() + 1);
    }
    assert_eq!(at, SENTENCE.chars().count());
    // Lines go down the page.
    assert!(
        layout
            .lines
            .windows(2)
            .all(|w| w[1].baseline > w[0].baseline)
    );
    // A wider box needs fewer lines.
    assert!(f.layout(&boxed(600.0)).lines.len() < layout.lines.len());
}

#[test]
fn a_word_longer_than_the_box_is_broken() {
    let mut f = common::fonts();
    let spec = TextSpec {
        text: "Supercalifragilisticexpialidocious".into(),
        ..boxed(120.0)
    };
    let layout = f.layout(&spec);
    assert!(layout.lines.len() >= 2);
    assert!(longest(&layout) <= 120.5);
}

#[test]
fn carets_grow_along_each_line() {
    let mut f = common::fonts();
    let layout = f.layout(&boxed(260.0));
    for line in &layout.lines {
        assert!(
            line.carets.windows(2).all(|w| w[1] >= w[0] - 0.01),
            "{:?}",
            line.carets
        );
        assert!(
            (line.carets[0] - line.x0).abs() < 0.5,
            "starts at the left edge"
        );
    }
}

#[test]
fn alignment_moves_lines_inside_the_box() {
    let mut f = common::fonts();
    let mut spec = boxed(300.0);
    spec.text = "short\nlonger line here".into();
    let left = f.layout(&spec);
    spec.align = TextAlign::Right;
    let right = f.layout(&spec);
    spec.align = TextAlign::Center;
    let centre = f.layout(&spec);
    for i in 0..2 {
        assert!(left.lines[i].x0.abs() < 0.01);
        assert!(
            (right.lines[i].x1 - 300.0).abs() < 0.5,
            "flush right: {}",
            right.lines[i].x1
        );
        let mid = (centre.lines[i].x0 + centre.lines[i].x1) / 2.0;
        assert!((mid - 150.0).abs() < 0.5, "centered: {mid}");
    }
}

#[test]
fn point_text_centres_about_the_anchor() {
    let mut f = common::fonts();
    let mut spec = TextSpec {
        box_width: None,
        ..boxed(0.0)
    };
    spec.text = "Centered".into();
    spec.align = TextAlign::Center;
    let l = f.layout(&spec);
    assert!((l.lines[0].x0 + l.lines[0].x1).abs() < 0.5);
    spec.align = TextAlign::Right;
    let l = f.layout(&spec);
    assert!(l.lines[0].x1.abs() < 0.5);
}

#[test]
fn justified_lines_fill_the_box_except_the_last() {
    let mut f = common::fonts();
    let mut spec = boxed(260.0);
    spec.align = TextAlign::JustifyLeft;
    let layout = f.layout(&spec);
    let n = layout.lines.len();
    assert!(n >= 3);
    for line in &layout.lines[..n - 1] {
        assert!((line.x1 - 260.0).abs() < 0.5, "fills the box: {}", line.x1);
    }
    assert!(layout.lines[n - 1].x1 < 255.0, "last line stays short");
    spec.align = TextAlign::JustifyAll;
    let all = f.layout(&spec);
    let last = &all.lines[all.lines.len() - 1];
    assert!((last.x1 - 260.0).abs() < 0.5 || last.chars.len() < 3);
}

#[test]
fn indents_and_spacing_move_lines() {
    let mut f = common::fonts();
    let mut spec = boxed(240.0);
    spec.text = "alpha beta gamma delta epsilon zeta\nsecond paragraph".into();
    let plain = f.layout(&spec);
    spec.set_para(0, |p| {
        p.indent_first = 30.0;
        p.indent_left = 10.0;
        p.indent_right = 20.0;
        p.space_after = 15.0;
    });
    let indented = f.layout(&spec);
    assert!(
        (indented.lines[0].x0 - 40.0).abs() < 0.01,
        "first line indent plus left"
    );
    assert!(
        (indented.lines[1].x0 - 10.0).abs() < 0.01,
        "later lines: left only"
    );
    assert!(
        indented.lines[0].x1 <= 240.0 - 20.0 + 0.5,
        "right indent respected"
    );
    let (a, b) = (plain.lines.last().unwrap(), indented.lines.last().unwrap());
    assert!(
        b.baseline > a.baseline + 14.0,
        "space after pushes the next paragraph down"
    );
}
