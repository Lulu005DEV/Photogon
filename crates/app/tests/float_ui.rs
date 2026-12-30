//! Selected pixels moved with the Move tool float until something else
//! changes the layer, as in Photoshop: moving them again brings back what
//! they covered.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run_command, settle, with_document};
use egui::{Event, Key, Modifiers};
use photogon::commands::Command;
use photogon::tools::Tool;

const RED: [u8; 4] = [255, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];
const CLEAR: [u8; 4] = [0; 4];

/// An 800 x 600 white picture with a red square at 300..400, selected, and
/// the Move tool chosen.
fn red_square() -> App {
    let mut h = with_document(800, 600);
    h.state_mut().foreground = RED;
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (300.0, 300.0), (400.0, 400.0));
    run_command(&mut h, Command::FillForeground);
    choose(&mut h, Tool::Move);
    h
}

fn key(h: &mut App, mods: Modifiers, k: Key) {
    h.key_press_modifiers(mods, k);
    settle(h);
}

fn drag_with(h: &mut App, mods: Modifiers, from: (f32, f32), to: (f32, f32)) {
    h.event(Event::ModifiersChanged(mods));
    h.step();
    drag(h, from, to);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.step();
}

#[test]
fn moving_back_brings_back_what_the_pixels_covered() {
    let mut h = red_square();
    drag(&mut h, (350.0, 350.0), (450.0, 350.0));
    assert_eq!((pixel(&h, 350, 350), pixel(&h, 450, 350)), (CLEAR, RED));
    drag(&mut h, (450.0, 350.0), (350.0, 350.0));
    assert_eq!(pixel(&h, 350, 350), RED);
    assert_eq!(
        pixel(&h, 450, 350),
        WHITE,
        "the white under the pixels came back"
    );
}

#[test]
fn arrow_keys_move_the_selected_pixels_and_they_float_too() {
    let mut h = red_square();
    key(&mut h, Modifiers::SHIFT, Key::ArrowRight);
    let layer = h.state().tab().unwrap().doc.active_layer().unwrap();
    assert_eq!(layer.props.offset, (0, 0), "the layer itself did not move");
    assert_eq!((pixel(&h, 305, 350), pixel(&h, 405, 350)), (CLEAR, RED));
    // Drag, nudge and drag again, then back to the start: nothing is lost.
    drag(&mut h, (360.0, 350.0), (460.0, 350.0));
    key(&mut h, Modifiers::NONE, Key::ArrowLeft);
    drag(&mut h, (459.0, 350.0), (350.0, 350.0));
    assert_eq!((pixel(&h, 350, 350), pixel(&h, 405, 350)), (RED, WHITE));
    assert_eq!(pixel(&h, 460, 350), WHITE);
    run_command(&mut h, Command::Deselect);
    assert_eq!((pixel(&h, 350, 350), pixel(&h, 450, 350)), (RED, WHITE));
}

#[test]
fn each_move_is_an_undo_step_and_undo_keeps_the_float() {
    let mut h = red_square();
    let steps = |h: &App| h.state().tab().unwrap().history.applied();
    let start = steps(&h);
    drag(&mut h, (350.0, 350.0), (450.0, 350.0));
    drag(&mut h, (450.0, 350.0), (550.0, 350.0));
    assert_eq!(steps(&h), start + 2);
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 450, 350), RED);
    // Still floating after the undo: moving back restores the white.
    drag(&mut h, (450.0, 350.0), (350.0, 350.0));
    assert_eq!((pixel(&h, 350, 350), pixel(&h, 450, 350)), (RED, WHITE));
}

#[test]
fn an_alt_drag_copy_floats_and_leaves_the_original() {
    let mut h = red_square();
    drag_with(&mut h, Modifiers::ALT, (350.0, 350.0), (500.0, 350.0));
    assert_eq!((pixel(&h, 350, 350), pixel(&h, 500, 350)), (RED, RED));
    drag(&mut h, (500.0, 350.0), (450.0, 350.0));
    assert_eq!(pixel(&h, 350, 350), RED, "the original is untouched");
    assert_eq!(pixel(&h, 450, 350), RED, "the copy moved");
    assert_eq!(pixel(&h, 530, 350), WHITE, "and uncovered the white");
}

#[test]
fn another_edit_puts_the_pixels_down() {
    let mut h = red_square();
    drag(&mut h, (350.0, 350.0), (450.0, 350.0));
    // Clearing part of the selection is an edit of the layer: the float ends.
    h.state_mut().tools.options.brush.size = 10.0;
    h.state_mut().foreground = [0, 0, 255, 255];
    choose(&mut h, Tool::Brush);
    drag(&mut h, (420.0, 320.0), (480.0, 320.0));
    choose(&mut h, Tool::Move);
    drag(&mut h, (450.0, 350.0), (350.0, 350.0));
    assert_eq!(pixel(&h, 350, 350), RED);
    assert_eq!(
        pixel(&h, 450, 350),
        CLEAR,
        "moved again, the pixels left a hole"
    );
}
