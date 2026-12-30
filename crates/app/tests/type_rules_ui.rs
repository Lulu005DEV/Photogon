//! Photoshop's rules for type: a click outside only commits, layers are
//! named after their words, and the options bar and Character panel.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, run_command, settle, with_document};
use egui::Event;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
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

fn name(h: &App) -> String {
    let doc = &h.state().tab().unwrap().doc;
    doc.active_layer().unwrap().props.name.clone()
}

fn layers(h: &App) -> usize {
    h.state().tab().unwrap().doc.rows().len()
}

fn type_text(h: &mut App, text: &str) {
    h.input_mut().events.push(Event::Text(text.into()));
    h.step();
    h.step();
}

fn typing(text: &str) -> App {
    let mut h = with_document(600, 400);
    choose(&mut h, Tool::Text);
    drag(&mut h, (60.0, 200.0), (60.0, 200.0));
    h.run_steps(4);
    type_text(&mut h, text);
    h
}

#[test]
fn a_click_outside_only_commits_and_the_next_one_starts_new_text() {
    let mut h = typing("One");
    drag(&mut h, (400.0, 60.0), (400.0, 60.0));
    assert!(h.state().tools.text.is_none(), "committed");
    assert_eq!(layers(&h), 2, "no new text yet");
    drag(&mut h, (400.0, 60.0), (400.0, 60.0));
    h.run_steps(3);
    assert!(h.state().tools.text.is_some());
    assert_eq!(layers(&h), 3);
}

#[test]
fn the_layer_is_named_after_its_words_until_it_is_renamed() {
    let mut h = typing("Winter");
    assert_eq!(name(&h), "Winter");
    type_text(&mut h, " sale, everything must go this weekend");
    assert_eq!(name(&h), "Winter sale, everything must");
    h.get_by_label("Done (Ctrl+Enter)").click();
    settle(&mut h);
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    tab.edit("Rename", |d| {
        d.layer_mut(id).unwrap().props.name = "Banner".into();
    });
    drag(&mut h, (70.0, 195.0), (70.0, 195.0));
    h.run_steps(3);
    type_text(&mut h, "X");
    assert!(spec(&h).text.contains('X'), "editing the same layer");
    assert_eq!(name(&h), "Banner");
}

#[test]
fn a_filter_on_text_asks_and_then_goes_on() {
    let mut h = typing("Blur me");
    h.get_by_label("Done (Ctrl+Enter)").click();
    settle(&mut h);
    assert!(Command::GaussianBlur.enabled(h.state()));
    run_command(&mut h, Command::GaussianBlur);
    h.get_by_label("Convert to Smart Object").click();
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.is_smart(doc.active.unwrap()));
    assert!(
        h.query_all_by_label("Radius (px)").next().is_some(),
        "the filter opened"
    );
}

#[test]
fn painting_on_text_asks_and_cancel_leaves_it_alone() {
    let mut h = typing("Paint me");
    choose(&mut h, Tool::Brush);
    settle(&mut h);
    let before = h.state().tab().unwrap().history.applied();
    drag(&mut h, (100.0, 300.0), (200.0, 300.0));
    assert!(h.query_by_label("Convert to Smart Object").is_none());
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert_eq!(h.state().tab().unwrap().history.applied(), before);
    assert!(!spec(&h).text.is_empty());
    drag(&mut h, (100.0, 300.0), (200.0, 300.0));
    h.get_by_label("Rasterize").click();
    settle(&mut h);
    drag(&mut h, (100.0, 300.0), (200.0, 300.0));
    let doc = &h.state().tab().unwrap().doc;
    assert!(matches!(
        doc.active_layer().unwrap().props.kind,
        LayerKind::Raster
    ));
    assert_eq!(common::pixel(&h, 150, 300), [0, 0, 0, 255]);
}

#[test]
fn filling_a_text_layer_recolors_the_text() {
    let mut h = typing("Red");
    h.get_by_label("Done (Ctrl+Enter)").click();
    settle(&mut h);
    h.state_mut().foreground = [200, 10, 20, 255];
    run_command(&mut h, Command::FillForeground);
    assert_eq!(spec(&h).color, [200, 10, 20, 255]);
}

#[test]
fn escape_closes_an_open_menu_and_leaves_the_typing_alone() {
    let mut h = with_document(800, 600);
    choose(&mut h, Tool::Text);
    let at = common::screen(&h, 100.0, 200.0);
    common::button(&mut h, at, true);
    common::button(&mut h, at, false);
    settle(&mut h);
    assert!(h.state().tools.text.is_some());
    h.state_mut().tools.listing = false;
    let menu = h
        .get_all_by_role(egui::accesskit::Role::ComboBox)
        .next()
        .unwrap()
        .rect()
        .center();
    common::button(&mut h, menu, true);
    common::button(&mut h, menu, false);
    h.step();
    h.step();
    assert!(egui::Popup::is_any_open(&h.ctx));
    h.key_press(egui::Key::Escape);
    h.step();
    h.step();
    assert!(!egui::Popup::is_any_open(&h.ctx));
    assert!(h.state().tools.text.is_some());
    h.key_press(egui::Key::Escape);
    h.step();
    h.step();
    assert!(h.state().tools.text.is_none());
}
