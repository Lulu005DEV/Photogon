//! Carets, clicks and word moves for editing text on the canvas.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use photogon_core::doc::TextSpec;

fn spec(text: &str, width: Option<f32>) -> TextSpec {
    TextSpec {
        text: text.into(),
        family: "Outfit".into(),
        size: 24.0,
        box_width: width,
        ..TextSpec::default()
    }
}

#[test]
fn carets_and_clicks_agree() {
    let mut f = common::fonts();
    let s = spec("Hello world\nsecond line", None);
    let layout = f.layout(&s);
    let total = s.char_count();
    for index in 0..=total {
        let Some((line, x)) = layout.caret(index) else {
            panic!("no caret at {index}")
        };
        let l = &layout.lines[line];
        let y = (l.top + l.bottom) / 2.0;
        assert_eq!(
            layout.index_at(x, y),
            index,
            "clicking where the caret sits at {index}"
        );
    }
    assert_eq!(
        layout.index_at(-50.0, -50.0),
        0,
        "above and left of everything is the start"
    );
    assert_eq!(
        layout.index_at(5000.0, 5000.0),
        total,
        "below and right is the end"
    );
}

#[test]
fn wrapped_lines_split_at_a_shared_boundary() {
    let mut f = common::fonts();
    let s = spec("alpha beta gamma delta epsilon zeta eta", Some(150.0));
    let layout = f.layout(&s);
    assert!(layout.lines.len() >= 3);
    let second = layout.lines[1].chars.start;
    assert_eq!(
        layout.line_of(second),
        1,
        "the break belongs to the next line"
    );
    assert_eq!(layout.line_of(second - 1), 0);
    let (_, last) = layout.line_span(0);
    assert!(
        last < second,
        "a click cannot land after the trailing space"
    );
}

#[test]
fn up_and_down_keep_the_column() {
    let mut f = common::fonts();
    let s = spec("aaaaaaaaaa\nbbbbbbbbbb\ncccccccccc", None);
    let layout = f.layout(&s);
    let total = s.char_count();
    let (_, goal) = layout.caret(15).unwrap();
    let down = layout.step_line(15, true, goal, total);
    assert!(
        (22..=32).contains(&down) && (down as i32 - 26).abs() <= 1,
        "{down}"
    );
    let up = layout.step_line(15, false, goal, total);
    assert!((up as i32 - 4).abs() <= 1, "{up}");
    assert_eq!(
        layout.step_line(3, false, 0.0, total),
        0,
        "up from the first line goes home"
    );
    assert_eq!(
        layout.step_line(25, true, 0.0, total),
        total,
        "down from the last goes to the end"
    );
}

#[test]
fn the_area_covers_the_box() {
    let mut f = common::fonts();
    let s = spec("short", Some(300.0));
    let a = f.layout(&s).area(s.box_width);
    assert!(a.x1 >= 300.0 && a.x0 <= 0.0 && a.y1 > a.y0);
}

#[test]
fn words_and_word_steps() {
    let s = spec("hello big-world  it's fine", None);
    assert_eq!(s.word_at(1), 0..5);
    assert_eq!(s.word_at(5), 0..5, "next to a word counts");
    assert_eq!(s.word_at(6), 6..9);
    assert_eq!(s.word_at(18), 17..21, "an apostrophe stays inside a word");
    assert_eq!(s.word_step(0, true), 5);
    assert_eq!(s.word_step(5, true), 9);
    assert_eq!(s.word_step(26, false), 22);
    assert_eq!(s.word_step(3, false), 0);
    assert_eq!(s.word_step(26, true), 26);
}

#[test]
fn vertical_text_has_carets_down_the_column() {
    let mut f = common::fonts();
    let mut s = spec("abc", None);
    s.vertical = true;
    let layout = f.layout(&s);
    let ys: Vec<f32> = (0..=3).map(|i| layout.caret(i).unwrap().1).collect();
    assert!(ys.windows(2).all(|w| w[1] > w[0]), "{ys:?}");
    let x = layout.glyphs[0].x;
    assert_eq!(layout.index_at(x + 5.0, ys[1] + 1.0), 1);
}
