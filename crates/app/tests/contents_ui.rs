//! Edit Contents, and what a smart object keeps of the layers in it.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run, settle, with_document};
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::{LayerKind, io};

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

/// A layer with a black box, made in the active tab.
fn boxed(h: &mut App, from: (f32, f32), to: (f32, f32)) {
    run(h, Command::NewLayer);
    choose(h, Tool::RectSelect);
    drag(h, from, to);
    run(h, Command::FillForeground);
    run(h, Command::Deselect);
}

/// A white page with two black boxes, both in one smart object.
fn two_in_one() -> App {
    let mut h = with_document(120, 100);
    boxed(&mut h, (0.0, 0.0), (30.0, 30.0));
    let first = h.state().tab().unwrap().doc.active.unwrap();
    boxed(&mut h, (80.0, 60.0), (120.0, 100.0));
    let tab = h.state_mut().tab_mut().unwrap();
    tab.chosen = vec![first, tab.doc.active.unwrap()];
    run(&mut h, Command::ConvertToSmart);
    h
}

fn active_is_smart(h: &App) -> bool {
    let doc = &h.state().tab().unwrap().doc;
    matches!(doc.active_layer().unwrap().props.kind, LayerKind::Smart(_))
}

#[test]
fn several_layers_become_one_smart_object_and_stay_inside_it() {
    let mut h = two_in_one();
    assert!(active_is_smart(&h));
    assert_eq!(h.state().tab().unwrap().doc.rows().len(), 2);
    assert_eq!((pixel(&h, 10, 10), pixel(&h, 100, 80)), (BLACK, BLACK));
    run(&mut h, Command::EditContents);
    assert_eq!(h.state().tabs.len(), 2);
    let inside = &h.state().tab().unwrap().doc;
    assert_eq!(inside.rows().len(), 2, "both layers are there");
}

#[test]
fn saving_the_inside_puts_it_back() {
    let mut h = two_in_one();
    run(&mut h, Command::EditContents);
    boxed(&mut h, (50.0, 40.0), (60.0, 50.0));
    run(&mut h, Command::Save);
    assert!(!h.state().tab().unwrap().modified(), "the inside is saved");
    h.state_mut().switch_to(0);
    settle(&mut h);
    assert_eq!(pixel(&h, 55, 45), BLACK, "the new box shows in the picture");
    assert_eq!(pixel(&h, 40, 10), WHITE);
    run(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 55, 45), WHITE, "and it is one step to undo");
    assert!(active_is_smart(&h));
}

#[test]
fn asking_again_goes_to_the_open_tab() {
    let mut h = two_in_one();
    run(&mut h, Command::EditContents);
    h.state_mut().switch_to(0);
    run(&mut h, Command::EditContents);
    assert_eq!((h.state().tabs.len(), h.state().current), (2, 1));
}

#[test]
fn a_saved_project_keeps_the_layers_inside() {
    let mut h = two_in_one();
    let path = common::temp_path("inside.photogon");
    io::project::save(&h.state().tab().unwrap().doc, &path).unwrap();
    let doc = io::open(&path).unwrap().doc;
    h.state_mut().add_tab(doc, "again".into(), None);
    settle(&mut h);
    assert!(active_is_smart(&h));
    run(&mut h, Command::EditContents);
    assert_eq!(h.state().tab().unwrap().doc.rows().len(), 2);
}
