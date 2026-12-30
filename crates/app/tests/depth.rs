//! Bit depth in the interface: Image > Mode, tools at 16 and 32 bits, undo.

#![allow(clippy::unwrap_used)]

mod common;

use common::{choose, drag, pixel, run_command, settle, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::Depth;

fn depth(h: &common::App) -> Depth {
    h.state().tab().unwrap().doc.depth
}

fn layer_depth(h: &common::App) -> Depth {
    let tab = h.state().tab().unwrap();
    tab.doc.active_layer().unwrap().pixels.depth()
}

#[test]
fn mode_commands_convert_and_undo() {
    let mut h = with_document(120, 80);
    assert_eq!(depth(&h), Depth::Eight);
    run_command(&mut h, Command::ModeSixteen);
    assert_eq!(
        (depth(&h), layer_depth(&h)),
        (Depth::Sixteen, Depth::Sixteen)
    );
    run_command(&mut h, Command::ModeFloat);
    assert_eq!(depth(&h), Depth::Float);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(
        (depth(&h), layer_depth(&h)),
        (Depth::Sixteen, Depth::Sixteen)
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!((depth(&h), layer_depth(&h)), (Depth::Eight, Depth::Eight));
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    settle(&mut h);
    assert_eq!(depth(&h), Depth::Sixteen);
    assert_eq!(pixel(&h, 10, 10), [255; 4], "white stays white");
}

#[test]
fn the_current_depth_is_greyed_out() {
    let mut h = with_document(50, 50);
    h.step();
    assert!(!Command::ModeEight.enabled(h.state()));
    assert!(Command::ModeSixteen.enabled(h.state()));
    run_command(&mut h, Command::ModeSixteen);
    assert!(!Command::ModeSixteen.enabled(h.state()));
    assert!(Command::ModeEight.enabled(h.state()));
}

#[test]
fn the_status_bar_shows_the_depth() {
    let mut h = with_document(50, 50);
    run_command(&mut h, Command::ModeSixteen);
    h.step();
    h.get_by_label("16 bit");
}

#[test]
fn brush_strokes_stay_at_the_document_depth() {
    for target in [Depth::Sixteen, Depth::Float] {
        let mut h = with_document(200, 200);
        let command = if target == Depth::Sixteen {
            Command::ModeSixteen
        } else {
            Command::ModeFloat
        };
        run_command(&mut h, command);
        choose(&mut h, Tool::Brush);
        drag(&mut h, (40.0, 100.0), (160.0, 100.0));
        assert_eq!(layer_depth(&h), target);
        assert_eq!(pixel(&h, 100, 100), [0, 0, 0, 255], "{target:?}");
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        settle(&mut h);
        assert_eq!(pixel(&h, 100, 100), [255; 4], "{target:?}");
    }
}

#[test]
fn text_layers_join_the_document_depth() {
    let mut h = with_document(200, 120);
    run_command(&mut h, Command::ModeFloat);
    let tab = h.state_mut().tab_mut().unwrap();
    tab.edit("Add stray 8-bit layer", |doc| {
        let id = doc.allocate_id();
        let mut layer = photogon_core::Layer::raster(id, "Stray");
        layer.pixels = photogon_core::Pixels::new(Depth::Eight);
        doc.insert_top(layer);
    });
    assert!(
        tab.doc.layers().all(|l| l.pixels.depth() == Depth::Float),
        "every layer is brought to the document's depth"
    );
}
