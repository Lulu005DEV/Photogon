//! Pointer gestures with a chosen button and modifier keys.

use egui::{Event, Modifiers, PointerButton, Pos2};

use super::App;

fn press(h: &mut App, at: Pos2, button: PointerButton, down: bool, modifiers: Modifiers) {
    h.input_mut().events.push(Event::PointerButton {
        pos: at,
        button,
        pressed: down,
        modifiers,
    });
}

pub fn move_to(h: &mut App, at: Pos2) {
    h.input_mut().events.push(Event::PointerMoved(at));
    h.step();
}

/// One click with any button, with frames after it for a popup to open.
pub fn click_at(h: &mut App, at: Pos2, button: PointerButton) {
    move_to(h, at);
    press(h, at, button, true, Modifiers::NONE);
    h.step();
    press(h, at, button, false, Modifiers::NONE);
    super::frames(h);
}

/// Presses at `a` and drags to `b`, and leaves the button down.
pub fn hold_drag(h: &mut App, a: Pos2, b: Pos2, button: PointerButton, modifiers: Modifiers) {
    h.input_mut()
        .events
        .push(Event::ModifiersChanged(modifiers));
    move_to(h, a);
    press(h, a, button, true, modifiers);
    h.step();
    for i in 1..=5 {
        move_to(h, a + (b - a) * (i as f32 / 5.0));
    }
}

pub fn let_go(h: &mut App, at: Pos2, button: PointerButton) {
    let modifiers = h.ctx.input(|i| i.modifiers);
    press(h, at, button, false, modifiers);
    h.step();
    h.input_mut()
        .events
        .push(Event::ModifiersChanged(Modifiers::NONE));
    super::settle(h);
}

pub fn click_with(h: &mut App, at: Pos2, modifiers: Modifiers) {
    h.input_mut()
        .events
        .push(Event::ModifiersChanged(modifiers));
    move_to(h, at);
    press(h, at, PointerButton::Primary, true, modifiers);
    h.step();
    press(h, at, PointerButton::Primary, false, modifiers);
    h.step();
    h.input_mut()
        .events
        .push(Event::ModifiersChanged(Modifiers::NONE));
    super::settle(h);
    // Keep clicks apart so that they are not read as a double click.
    h.run_steps(30);
}

/// A drag with the main button and modifier keys held, let go at the end.
pub fn drag_with(h: &mut App, a: Pos2, b: Pos2, modifiers: Modifiers) {
    hold_drag(h, a, b, PointerButton::Primary, modifiers);
    press(h, b, PointerButton::Primary, false, modifiers);
    h.step();
    h.input_mut()
        .events
        .push(Event::ModifiersChanged(Modifiers::NONE));
    h.step();
}

pub fn double_click(h: &mut App, at: Pos2) {
    // Not the third click after two others.
    h.run_steps(40);
    move_to(h, at);
    for _ in 0..2 {
        press(h, at, PointerButton::Primary, true, Modifiers::NONE);
        h.step();
        press(h, at, PointerButton::Primary, false, Modifiers::NONE);
        h.step();
    }
    super::settle(h);
}
