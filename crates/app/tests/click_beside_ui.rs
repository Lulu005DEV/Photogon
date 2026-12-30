//! A click beside a window does nothing; Escape still closes it.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, button, run_command, settle, with_document};
use egui::{Event, Key, pos2};
use photogon::commands::Command;

fn escape(h: &mut App) {
    h.key_press(Key::Escape);
    settle(h);
}

#[test]
fn a_click_beside_a_window_keeps_it_and_escape_closes_it() {
    for command in [
        Command::ImageSize,
        Command::Preferences,
        Command::CanvasSize,
        Command::GaussianBlur,
    ] {
        let mut h = with_document(100, 100);
        run_command(&mut h, command);
        assert!(h.state().dialog.is_some(), "{command:?} opens a window");
        let beside = pos2(60.0, 80.0);
        h.event(Event::PointerMoved(beside));
        button(&mut h, beside, true);
        h.step();
        button(&mut h, beside, false);
        settle(&mut h);
        assert!(h.state().dialog.is_some(), "{command:?} stays");
        escape(&mut h);
        assert!(h.state().dialog.is_none(), "{command:?} closes");
    }
}
