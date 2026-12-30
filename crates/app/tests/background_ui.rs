//! The Background layer in use: new documents, Delete, the Eraser, the Move
//! tool, and turning it into an ordinary layer and back.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, harness, pixel, run_command, settle};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::{Dialog, NewDocument, NewFill};
use photogon::tools::Tool;
use photogon_core::{Document, Layer};

const BLUE: [u8; 4] = [0, 0, 255, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

/// A white 600 x 400 picture made as File > New makes it, with blue as the
/// background colour.
fn background_picture() -> App {
    let mut h = harness();
    let doc = NewDocument {
        width: 600.0,
        height: 400.0,
        ..NewDocument::default()
    }
    .create([[0, 0, 0, 255], WHITE]);
    h.state_mut().new_untitled(doc);
    h.state_mut().background = BLUE;
    settle(&mut h);
    h
}

fn doc(h: &App) -> &Document {
    &h.state().tab().unwrap().doc
}

fn active(h: &App) -> &Layer {
    doc(h).active_layer().unwrap()
}

#[test]
fn new_documents_start_with_a_background_unless_transparent() {
    let h = background_picture();
    assert!(active(&h).is_background());
    assert_eq!(active(&h).props.name, "Background");
    let clear = NewDocument {
        fill: NewFill::Transparent,
        ..NewDocument::default()
    }
    .create([RED, WHITE]);
    assert!(clear.background().is_none());
    assert_eq!(clear.active_layer().unwrap().props.name, "Layer 1");
    let coloured = NewDocument {
        fill: NewFill::Background,
        ..NewDocument::default()
    }
    .create([RED, BLUE]);
    assert_eq!(coloured.active_layer().unwrap().pixel8(5, 5), BLUE);
}

#[test]
fn delete_and_the_eraser_leave_the_background_colour() {
    let mut h = background_picture();
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (100.0, 100.0), (200.0, 200.0));
    run_command(&mut h, Command::Clear);
    assert_eq!(pixel(&h, 150, 150), BLUE);
    run_command(&mut h, Command::Deselect);
    h.state_mut().tools.options.eraser.size = 20.0;
    choose(&mut h, Tool::Eraser);
    drag(&mut h, (300.0, 300.0), (400.0, 300.0));
    assert_eq!(pixel(&h, 350, 300), BLUE);
    assert!(active(&h).is_background());
}

#[test]
fn the_move_tool_cannot_move_the_background_but_moves_its_selected_pixels() {
    let mut h = background_picture();
    choose(&mut h, Tool::Move);
    drag(&mut h, (300.0, 200.0), (350.0, 200.0));
    assert_eq!(active(&h).props.offset, (0, 0));
    assert!(h.state().status.contains("Background layer is locked"));
    h.state_mut().foreground = RED;
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (100.0, 100.0), (150.0, 150.0));
    run_command(&mut h, Command::FillForeground);
    choose(&mut h, Tool::Move);
    drag(&mut h, (120.0, 120.0), (320.0, 120.0));
    assert_eq!((pixel(&h, 125, 125), pixel(&h, 325, 125)), (BLUE, RED));
}

#[test]
fn layer_from_background_through_the_new_layer_dialog() {
    let mut h = background_picture();
    run_command(&mut h, Command::LayerFromBackground);
    let named = match &h.state().dialog {
        Some(Dialog::NewLayer(d)) => (d.name.clone(), d.from_background),
        _ => panic!("no New Layer dialog"),
    };
    assert_eq!(named, ("Layer 0".to_owned(), true));
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(active(&h).props.name, "Layer 0");
    assert!(doc(&h).background().is_none());
    // And back again.
    assert!(Command::BackgroundFromLayer.enabled(h.state()));
    run_command(&mut h, Command::BackgroundFromLayer);
    assert!(active(&h).is_background());
}

#[test]
fn the_background_keeps_its_place_and_has_no_style() {
    let mut h = background_picture();
    for command in [
        Command::RaiseLayer,
        Command::LayerStyle,
        Command::GroupLayers,
        Command::LockAll,
    ] {
        assert!(!command.enabled(h.state()), "{command:?} on the Background");
    }
    run_command(&mut h, Command::NewLayer);
    assert!(
        !Command::LowerLayer.enabled(h.state()),
        "nothing goes below it"
    );
    assert!(Command::LayerStyle.enabled(h.state()));
}

#[test]
fn the_background_eraser_makes_an_ordinary_layer_in_one_undo_step() {
    let mut h = background_picture();
    h.state_mut().tools.options.erasers.background.size = 20.0;
    choose(&mut h, Tool::BackgroundEraser);
    drag(&mut h, (300.0, 300.0), (400.0, 300.0));
    assert!(doc(&h).background().is_none());
    assert_eq!(active(&h).props.name, "Layer 0");
    run_command(&mut h, Command::Undo);
    assert!(active(&h).is_background());
}
