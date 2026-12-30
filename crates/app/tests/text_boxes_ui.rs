//! Number boxes and undo while text is being edited, and the text's box.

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

fn type_text(h: &mut App, text: &str) {
    h.input_mut().events.push(Event::Text(text.into()));
    h.run_steps(2);
}

fn press(h: &mut App, mods: Modifiers, key: Key) {
    h.key_press_modifiers(mods, key);
    h.run_steps(3);
}

/// Types into a Size box: the first is the options bar's, the second the
/// Character panel's.
fn type_size(h: &mut App, which: usize, text: &str) {
    let at = h.query_all_by_label("Size").nth(which).unwrap();
    at.click();
    common::frames(h);
    press(h, Modifiers::COMMAND, Key::A);
    type_text(h, text);
}

fn typing(text: &str) -> App {
    let mut h = with_document(400, 300);
    common::panels::only_panel(&mut h, photogon::workspace::layout::PanelId::Character);
    choose(&mut h, Tool::Text);
    drag(&mut h, (30.0, 100.0), (30.0, 100.0));
    h.run_steps(4);
    type_text(&mut h, text);
    h
}

#[test]
fn enter_in_a_size_box_ends_the_box_and_not_the_line() {
    for which in [0, 1] {
        let mut h = typing("Hello");
        press(&mut h, Modifiers::COMMAND, Key::A);
        type_size(&mut h, which, "60");
        press(&mut h, Modifiers::NONE, Key::Enter);
        assert_eq!(spec(&h).text, "Hello", "no new line, and nothing replaced");
        assert!(h.state().tools.text.is_some(), "still editing the text");
        let s = spec(&h);
        let size = s.runs.first().and_then(|r| r.style.size).unwrap_or(s.size);
        assert!((size - 60.0).abs() < 0.5, "box {which}: {size}");
        // The keyboard is the text's again.
        type_text(&mut h, "Bye");
        assert_eq!(spec(&h).text, "Bye");
    }
}

#[test]
fn escape_in_a_size_box_leaves_the_text_as_it_is() {
    for which in [0, 1] {
        let mut h = typing("Hello");
        type_size(&mut h, which, "90");
        press(&mut h, Modifiers::NONE, Key::Escape);
        assert_eq!(spec(&h).text, "Hello");
        assert!(h.state().tools.text.is_some(), "Escape closed the box only");
    }
}

#[test]
fn undo_while_typing_goes_back_a_word_at_a_time() {
    let mut h = typing("One");
    type_text(&mut h, " ");
    for c in ["t", "w", "o"] {
        type_text(&mut h, c);
    }
    assert_eq!(spec(&h).text, "One two");
    press(&mut h, Modifiers::COMMAND, Key::Z);
    let first = spec(&h).text;
    assert!(first.len() < 7 && first.starts_with("One"), "{first:?}");
    press(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert_eq!(spec(&h).text, "One two");
    assert!(h.state().tools.text.is_some());
}

#[test]
fn typing_over_chosen_text_is_one_step() {
    let mut h = typing("Hello");
    press(&mut h, Modifiers::COMMAND, Key::A);
    for c in ["B", "y", "e"] {
        type_text(&mut h, c);
    }
    assert_eq!(spec(&h).text, "Bye");
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(spec(&h).text, "Hello");
}

#[test]
fn leaving_text_empty_leaves_no_layer_behind() {
    let mut h = typing("Gone");
    let rows = |h: &App| h.state().tab().unwrap().doc.rows().len();
    let with = rows(&h);
    press(&mut h, Modifiers::COMMAND, Key::A);
    press(&mut h, Modifiers::NONE, Key::Backspace);
    press(&mut h, Modifiers::COMMAND, Key::Enter);
    settle(&mut h);
    assert_eq!(rows(&h), with - 1);
}
