//! The Character and Paragraph panels format the selection, the next typed
//! characters or the whole layer.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, settle, with_document};
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::tools::Tool;
use photogon_core::LayerKind;
use photogon_core::doc::{TextAlign, TextSpec};

fn spec(h: &App) -> TextSpec {
    let doc = &h.state().tab().unwrap().doc;
    match &doc.active_layer().unwrap().props.kind {
        LayerKind::Text(s) => (**s).clone(),
        _ => panic!("the active layer is not text"),
    }
}

fn type_text(h: &mut App, text: &str) {
    h.input_mut().events.push(Event::Text(text.into()));
    h.step();
    h.step();
}

fn key(h: &mut App, mods: Modifiers, key: Key) {
    h.key_press_modifiers(mods, key);
    h.step();
    h.step();
}

/// Starts typing and opens the Character and Paragraph panels.
fn typing() -> App {
    let mut h = with_document(300, 200);
    choose(&mut h, Tool::Text);
    drag(&mut h, (30.0, 100.0), (30.0, 100.0));
    h.run_steps(4);
    use photogon::workspace::layout::PanelId as P;
    common::only_panels(&mut h, &[P::Character, P::Paragraph]);
    h
}

/// Scrolls the side panel to the control first, as a person would.
fn click(h: &mut App, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(label).click();
    h.run_steps(3);
}

#[test]
fn the_character_panel_styles_the_selected_letters() {
    let mut h = typing();
    type_text(&mut h, "ab cd");
    key(&mut h, Modifiers::COMMAND, Key::A);
    click(&mut h, "U");
    let s = spec(&h);
    assert!((0..5).all(|i| s.filled_at(i).underline == Some(true)));
    // Only one letter: the space in the middle.
    key(&mut h, Modifiers::NONE, Key::Home);
    key(&mut h, Modifiers::NONE, Key::ArrowRight);
    key(&mut h, Modifiers::NONE, Key::ArrowRight);
    key(&mut h, Modifiers::SHIFT, Key::ArrowRight);
    click(&mut h, "S");
    let s = spec(&h);
    assert_eq!(s.filled_at(2).strike, Some(true));
    assert_eq!(s.filled_at(0).strike, Some(false));
    assert_eq!(s.filled_at(4).strike, Some(false));
    settle(&mut h);
}

#[test]
fn a_setting_with_no_selection_applies_to_what_is_typed_next() {
    let mut h = typing();
    type_text(&mut h, "ab");
    click(&mut h, "TT");
    assert_eq!(spec(&h).filled_at(0).caps, None, "nothing typed yet");
    type_text(&mut h, "cd");
    let s = spec(&h);
    assert_eq!(s.text, "abcd");
    assert_eq!(s.filled_at(3).caps, Some(photogon_core::doc::Caps::All));
    assert_eq!(s.filled_at(0).caps, None);
}

#[test]
fn the_paragraph_panel_changes_only_the_paragraph_with_the_caret() {
    let mut h = typing();
    type_text(&mut h, "first");
    key(&mut h, Modifiers::NONE, Key::Enter);
    type_text(&mut h, "second");
    click(&mut h, "Align center");
    let s = spec(&h);
    assert_eq!(s.para_style(1).align, Some(TextAlign::Center));
    assert_eq!(s.para_style(0).align, None);
    assert_eq!(s.align, TextAlign::Left);
}

#[test]
fn alignment_of_a_single_paragraph_is_the_layers_own() {
    let mut h = typing();
    type_text(&mut h, "only");
    click(&mut h, "Justify all");
    let s = spec(&h);
    assert_eq!(s.align, TextAlign::JustifyAll);
    assert!(s.paras.is_empty());
}

#[test]
fn a_text_layer_that_is_not_being_edited_formats_as_a_whole() {
    let mut h = typing();
    type_text(&mut h, "whole");
    h.get_by_label("Done (Ctrl+Enter)").click();
    settle(&mut h);
    choose(&mut h, Tool::Move);
    click(&mut h, "U");
    let s = spec(&h);
    assert!((0..5).all(|i| s.filled_at(i).underline == Some(true)));
}

#[test]
fn point_text_converts_to_a_paragraph_box_and_back() {
    let mut h = typing();
    type_text(&mut h, "some words");
    click(&mut h, "Convert to paragraph text");
    assert!(spec(&h).box_width.is_some());
    click(&mut h, "Convert to point text");
    assert!(spec(&h).box_width.is_none());
}
