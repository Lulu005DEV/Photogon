//! Typing straight onto the canvas: caret, selection, paragraph boxes,
//! Type Mask and vertical type.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, settle, with_document};
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::tools::Tool;
use photogon_core::LayerKind;
use photogon_core::doc::TextSpec;

fn spec(h: &App) -> TextSpec {
    let doc = &h.state().tab().unwrap().doc;
    match &doc.active_layer().unwrap().props.kind {
        LayerKind::Text(s) => (**s).clone(),
        _ => panic!("the active layer is not text"),
    }
}

fn layers(h: &App) -> usize {
    h.state().tab().unwrap().doc.rows().len()
}

fn applied(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

fn type_text(h: &mut App, text: &str) {
    h.input_mut().events.push(Event::Text(text.into()));
    h.step();
    h.step();
}

fn press(h: &mut App, mods: Modifiers, key: Key) {
    h.key_press_modifiers(mods, key);
    h.step();
    h.step();
}

fn plain(h: &mut App, key: Key) {
    press(h, Modifiers::NONE, key);
}

/// Clicks on the canvas, then lets the editor take focus.
fn start(h: &mut App, tool: Tool, at: (f32, f32)) {
    choose(h, tool);
    drag(h, at, at);
    h.run_steps(4);
}

fn finish(h: &mut App) {
    h.get_by_label("Done (Ctrl+Enter)").click();
    settle(h);
}

#[test]
fn the_caret_moves_and_edits_in_the_middle_of_the_text() {
    let mut h = with_document(300, 200);
    start(&mut h, Tool::Text, (30.0, 100.0));
    type_text(&mut h, "Hello");
    plain(&mut h, Key::ArrowLeft);
    plain(&mut h, Key::ArrowLeft);
    type_text(&mut h, "X");
    assert_eq!(spec(&h).text, "HelXlo");
    plain(&mut h, Key::Backspace);
    assert_eq!(spec(&h).text, "Hello");
    plain(&mut h, Key::Delete);
    assert_eq!(spec(&h).text, "Helo");
    press(&mut h, Modifiers::NONE, Key::Home);
    type_text(&mut h, ">");
    assert_eq!(spec(&h).text, ">Helo");
    finish(&mut h);
    assert_eq!(layers(&h), 2);
    assert_eq!(applied(&h), 1, "all the typing is one undo step");
}

#[test]
fn a_selection_is_replaced_by_what_is_typed() {
    let mut h = with_document(300, 200);
    start(&mut h, Tool::Text, (30.0, 100.0));
    type_text(&mut h, "one two");
    press(&mut h, Modifiers::SHIFT, Key::Home);
    assert_eq!(h.state().tools.text.as_ref().unwrap().selection(), 0..7);
    type_text(&mut h, "three");
    assert_eq!(spec(&h).text, "three");
    press(&mut h, Modifiers::COMMAND, Key::A);
    plain(&mut h, Key::Backspace);
    assert_eq!(spec(&h).text, "");
    finish(&mut h);
}

#[test]
fn enter_starts_a_new_paragraph() {
    let mut h = with_document(300, 200);
    start(&mut h, Tool::Text, (30.0, 60.0));
    type_text(&mut h, "top");
    plain(&mut h, Key::Enter);
    type_text(&mut h, "bottom");
    let s = spec(&h);
    assert_eq!(s.text, "top\nbottom");
    assert_eq!(s.paragraph_count(), 2);
    assert!(s.box_width.is_none(), "a click makes point text");
    finish(&mut h);
}

#[test]
fn dragging_makes_a_paragraph_box_that_wraps() {
    let mut h = with_document(300, 200);
    choose(&mut h, Tool::Text);
    drag(&mut h, (20.0, 30.0), (130.0, 120.0));
    h.run_steps(4);
    type_text(&mut h, "a good many words that will not fit on one line");
    let s = spec(&h);
    let width = s.box_width.expect("a paragraph box");
    assert!(
        (width - 110.0).abs() < 2.0,
        "box is as wide as the drag: {width}"
    );
    let lines = h
        .state()
        .tools
        .text
        .as_ref()
        .unwrap()
        .layout()
        .unwrap()
        .lines
        .len();
    assert!(lines > 1, "the text wrapped into {lines} lines");
    finish(&mut h);
}

#[test]
fn escape_leaves_nothing_behind() {
    let mut h = with_document(300, 200);
    start(&mut h, Tool::Text, (30.0, 100.0));
    type_text(&mut h, "never kept");
    plain(&mut h, Key::Escape);
    settle(&mut h);
    assert_eq!(layers(&h), 1);
    assert_eq!(applied(&h), 0);
    assert!(h.state().tools.text.is_none());
}

#[test]
fn clicking_text_again_reopens_it_with_the_caret_there() {
    let mut h = with_document(300, 200);
    start(&mut h, Tool::Text, (30.0, 100.0));
    type_text(&mut h, "Hello");
    finish(&mut h);
    let layer = h.state().tab().unwrap().doc.active;
    // Click a little inside the text, near its start.
    drag(&mut h, (36.0, 95.0), (36.0, 95.0));
    h.run_steps(4);
    let session = h.state().tools.text.as_ref().expect("editing again");
    assert_eq!(Some(session.layer), layer);
    assert!(
        session.caret < 5,
        "caret is inside the word: {}",
        session.caret
    );
    type_text(&mut h, "!");
    assert_eq!(layers(&h), 2, "no second layer was made");
    assert!(spec(&h).text.contains('!'));
    finish(&mut h);
    assert_eq!(applied(&h), 2, "creating and editing are two steps");
}

#[test]
fn type_mask_turns_the_letters_into_a_selection() {
    let mut h = with_document(300, 200);
    start(&mut h, Tool::TypeMask, (30.0, 120.0));
    type_text(&mut h, "HI");
    finish(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.rows().len(), 1, "a mask adds no layer");
    let b = photogon_core::select::bounds(doc).expect("a selection");
    assert!(b.w > 10 && b.h > 10, "{b:?}");
    assert_eq!(applied(&h), 1);
    h.state_mut().tab_mut().unwrap().undo();
    settle(&mut h);
    assert!(photogon_core::select::bounds(&h.state().tab().unwrap().doc).is_none());
}

#[test]
fn vertical_type_stacks_the_characters() {
    let mut h = with_document(300, 300);
    start(&mut h, Tool::VerticalText, (60.0, 40.0));
    type_text(&mut h, "ABC");
    let s = spec(&h);
    assert!(s.vertical);
    finish(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    let b = doc.active_layer().unwrap().pixel_bounds();
    assert!(
        b.h > b.w,
        "three stacked letters are taller than wide: {b:?}"
    );
}

#[test]
fn a_double_click_takes_the_word_under_it() {
    let mut h = with_document(640, 420);
    start(&mut h, Tool::Text, (60.0, 200.0));
    type_text(&mut h, "one two");
    let b = {
        let doc = &h.state().tab().unwrap().doc;
        doc.active_layer().unwrap().pixel_bounds()
    };
    // Well inside the second word.
    let at = common::screen(&h, b.right() as f32 - 8.0, b.y as f32 + b.h as f32 / 2.0);
    common::mouse::double_click(&mut h, at);
    type_text(&mut h, "six");
    finish(&mut h);
    assert_eq!(spec(&h).text, "one six");
}
