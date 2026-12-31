//! 0.2 Phase 1: Move tool behaviour and keyboard and mouse habits.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run_command, screen, settle, with_document};
use egui::{Event, Key, Modifiers, MouseWheelUnit, vec2};
use photogon::commands::Command;
use photogon::tools::Tool;

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

fn key(h: &mut App, mods: Modifiers, k: Key) {
    h.key_press_modifiers(mods, k);
    settle(h);
}

/// A white canvas with a black square at 20..60.
fn spot() -> App {
    let mut h = with_document(200, 200);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (20.0, 20.0), (60.0, 60.0));
    run_command(&mut h, Command::FillForeground);
    h
}

fn drag_with(h: &mut App, mods: Modifiers, from: (f32, f32), to: (f32, f32)) {
    h.event(Event::ModifiersChanged(mods));
    h.step();
    drag(h, from, to);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.step();
}

#[test]
fn shift_letter_cycles_a_group_and_the_letter_returns_to_it() {
    let mut h = with_document(100, 100);
    choose(&mut h, Tool::Move);
    key(&mut h, Modifiers::NONE, Key::M);
    assert_eq!(h.state().tools.current, Tool::RectSelect);
    key(&mut h, Modifiers::NONE, Key::M);
    assert_eq!(
        h.state().tools.current,
        Tool::RectSelect,
        "the plain letter stays put"
    );
    key(&mut h, Modifiers::SHIFT, Key::M);
    assert_eq!(h.state().tools.current, Tool::EllipseSelect);
    key(&mut h, Modifiers::NONE, Key::V);
    key(&mut h, Modifiers::NONE, Key::M);
    assert_eq!(
        h.state().tools.current,
        Tool::EllipseSelect,
        "remembers the last one"
    );
}

#[test]
fn number_keys_set_opacity_and_flow() {
    let mut h = with_document(100, 100);
    choose(&mut h, Tool::Brush);
    key(&mut h, Modifiers::NONE, Key::Num4);
    assert!((h.state().tools.options.brush.opacity - 0.4).abs() < 1e-6);
    key(&mut h, Modifiers::SHIFT, Key::Num7);
    assert!((h.state().tools.options.brush.flow - 0.7).abs() < 1e-6);
    key(&mut h, Modifiers::NONE, Key::Num0);
    assert!((h.state().tools.options.brush.opacity - 1.0).abs() < 1e-6);
    // Other tools change the selected layer's opacity, as one undo step.
    choose(&mut h, Tool::Move);
    key(&mut h, Modifiers::NONE, Key::Num5);
    let opacity = |h: &App| {
        h.state()
            .tab()
            .unwrap()
            .doc
            .active_layer()
            .unwrap()
            .props
            .opacity
    };
    assert!((opacity(&h) - 0.5).abs() < 1e-6);
    run_command(&mut h, Command::Undo);
    assert!((opacity(&h) - 1.0).abs() < 1e-6);
}

#[test]
fn shift_brackets_change_hardness() {
    let mut h = with_document(100, 100);
    choose(&mut h, Tool::Brush);
    let (size, hard) = {
        let b = &h.state().tools.options.brush;
        (b.size, b.hardness)
    };
    key(&mut h, Modifiers::SHIFT, Key::OpenBracket);
    let b = &h.state().tools.options.brush;
    assert!(b.hardness < hard && (b.size - size).abs() < 1e-6);
    key(&mut h, Modifiers::SHIFT, Key::CloseBracket);
    key(&mut h, Modifiers::SHIFT, Key::CloseBracket);
    assert!(h.state().tools.options.brush.hardness > hard);
    key(&mut h, Modifiers::NONE, Key::CloseBracket);
    assert!(
        h.state().tools.options.brush.size > size,
        "plain bracket still resizes"
    );
}

#[test]
fn alt_scroll_zooms_about_the_pointer() {
    let mut h = with_document(200, 200);
    h.step();
    let before = h.state().tab().unwrap().view.zoom;
    let at = screen(&h, 100.0, 100.0);
    h.input_mut().events.push(Event::PointerMoved(at));
    h.event(Event::ModifiersChanged(Modifiers::ALT));
    h.step();
    h.input_mut().events.push(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, 120.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::ALT,
    });
    settle(&mut h);
    assert!(h.state().tab().unwrap().view.zoom > before);
}

#[test]
fn move_with_a_selection_moves_the_pixels() {
    let mut h = spot();
    choose(&mut h, Tool::Move);
    drag(&mut h, (40.0, 40.0), (120.0, 40.0));
    assert_eq!(pixel(&h, 40, 40)[3], 0, "left a hole behind");
    assert_eq!(pixel(&h, 120, 40), BLACK, "the pixels moved");
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 40, 40), BLACK, "one undo puts them back");
    assert!(h.state().tab().unwrap().doc.selection.is_some());
}

#[test]
fn alt_drag_duplicates_layers_and_ctrl_gives_a_temporary_move() {
    let mut h = spot();
    // The square on a layer of its own, then no selection.
    run_command(&mut h, Command::LayerViaCopy);
    run_command(&mut h, Command::Deselect);
    choose(&mut h, Tool::Move);
    let count = h.state().tab().unwrap().doc.layer_count();
    drag_with(&mut h, Modifiers::ALT, (40.0, 40.0), (140.0, 40.0));
    assert_eq!(h.state().tab().unwrap().doc.layer_count(), count + 1);
    assert_eq!(pixel(&h, 140, 40), BLACK, "the copy was moved");
    assert_eq!(pixel(&h, 40, 40), BLACK, "the original stayed");
    run_command(&mut h, Command::Undo);
    assert_eq!(
        h.state().tab().unwrap().doc.layer_count(),
        count,
        "one undo step"
    );
    run_command(&mut h, Command::Redo);
    // Ctrl-drag with the brush moves the layer under the pointer, no painting.
    choose(&mut h, Tool::Brush);
    drag_with(&mut h, Modifiers::COMMAND, (140.0, 40.0), (140.0, 100.0));
    assert_eq!(pixel(&h, 140, 100), BLACK);
    assert_eq!(pixel(&h, 140, 40), WHITE);
    assert_eq!(h.state().tab().unwrap().doc.layer_count(), count + 1);
}

#[test]
fn a_position_lock_stops_the_move_tool() {
    let mut h = with_document(200, 200);
    let id = h.state().tab().unwrap().doc.active.unwrap();
    {
        let tab = h.state_mut().tab_mut().unwrap();
        tab.doc.layer_mut(id).unwrap().props.locks.position = true;
    }
    choose(&mut h, Tool::Move);
    let before = h.state().tab().unwrap().doc.layer(id).unwrap().props.offset;
    drag(&mut h, (50.0, 50.0), (90.0, 90.0));
    assert_eq!(
        h.state().tab().unwrap().doc.layer(id).unwrap().props.offset,
        before
    );
    assert!(h.state().status.contains("locked"));
}

#[test]
fn delete_clears_a_selection_or_else_removes_the_layer() {
    let mut h = spot();
    key(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(pixel(&h, 40, 40)[3], 0, "the selected pixels were cleared");
    let layers = h.state().tab().unwrap().doc.layer_count();
    assert_eq!(layers, 1, "and the layer stayed");
    run_command(&mut h, Command::Deselect);
    let count = |h: &App| h.state().tab().unwrap().doc.layer_count();
    run_command(&mut h, Command::LayerViaCopy);
    assert_eq!(count(&h), 2);
    key(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(count(&h), 1, "no selection: the layer goes");
    run_command(&mut h, Command::Undo);
    assert_eq!(count(&h), 2);
    run_command(&mut h, Command::Redo);
    key(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(count(&h), 1, "but not the last one");
}

#[test]
fn crop_starts_with_a_box_around_the_image() {
    let mut h = with_document(120, 80);
    choose(&mut h, Tool::Crop);
    h.step();
    h.step();
    let rect = h.state().tools.crop.unwrap().pixels();
    assert_eq!((rect.x, rect.y, rect.w, rect.h), (0, 0, 120, 80));
}
