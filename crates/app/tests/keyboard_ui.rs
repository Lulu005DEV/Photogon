//! The keyboard in windows: numbers can be typed at once, Tab stays inside,
//! Enter accepts what was typed and Escape gives up.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, frames, pixel, run, settle, with_document};
use egui::{Event, Key};
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::tools::Tool;

/// The left half black.
fn halves() -> App {
    let mut h = with_document(200, 100);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (0.0, 0.0), (100.0, 100.0));
    run(&mut h, Command::FillForeground);
    run(&mut h, Command::Deselect);
    h
}

fn write(h: &mut App, text: &str) {
    h.input_mut().events.push(Event::Text(text.into()));
    frames(h);
}

#[test]
fn a_number_typed_right_away_is_the_radius_and_enter_accepts_it() {
    let mut h = halves();
    let before = common::steps(&h);
    run(&mut h, Command::GaussianBlur);
    frames(&mut h);
    write(&mut h, "30");
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(h.state().dialog.is_none(), "one Enter is enough");
    let wide = pixel(&h, 130, 50)[0];
    assert!(wide < 245, "a radius of 30 reaches 30 pixels: {wide}");
    assert_eq!(common::steps(&h), before + 1);
}

#[test]
fn escape_gives_up_even_while_a_number_is_typed() {
    let mut h = halves();
    run(&mut h, Command::GaussianBlur);
    frames(&mut h);
    write(&mut h, "30");
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().dialog.is_none());
    assert_eq!(pixel(&h, 130, 50), [255; 4]);
}

#[test]
fn tab_stays_inside_the_window() {
    let mut h = halves();
    run(&mut h, Command::UnsharpMask);
    frames(&mut h);
    let inside = |h: &App| {
        let area = h
            .ctx
            .memory(|m| m.focused())
            .and_then(|id| h.ctx.read_response(id));
        area.map(|r| r.layer_id)
    };
    let window = inside(&h);
    assert!(window.is_some(), "a number has the keyboard");
    for _ in 0..12 {
        h.key_press(Key::Tab);
        frames(&mut h);
        assert_eq!(inside(&h), window);
    }
    assert!(matches!(h.state().dialog, Some(Dialog::Effect(_))));
}

#[test]
fn enter_closes_a_message() {
    let mut h = with_document(20, 20);
    h.state_mut()
        .warn("Opened with some changes", vec!["One".into()]);
    frames(&mut h);
    assert!(h.state().dialog.is_some());
    h.key_press(Key::Enter);
    frames(&mut h);
    assert!(h.state().dialog.is_none());
}
