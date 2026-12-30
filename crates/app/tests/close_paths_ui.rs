//! Every way of closing asks about unsaved work (0.2 rule, checked again for
//! the 0.2.0 release): File > Exit, Ctrl+Q, Close (Ctrl+W), a tab's close
//! button and Close All. The window's own close button is in `tests/quit.rs`.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, frames, settle, with_document};
use egui::{Event, Key, Modifiers, ViewportCommand, ViewportEvent, ViewportId};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;

fn edited() -> App {
    let mut h = with_document(100, 80);
    let ctx = h.ctx.clone();
    h.state_mut().run(&ctx, Command::NewLayer);
    settle(&mut h);
    h
}

fn sent(h: &App, command: &ViewportCommand) -> bool {
    let output = h.output().viewport_output.get(&ViewportId::ROOT);
    output.is_some_and(|v| v.commands.contains(command))
}

/// Ctrl+Q, queued for the next frame. (The harness's own key press runs frames
/// of its own, so the close request it causes would be missed.)
fn ctrl_q(h: &mut App) {
    h.input_mut().events.push(Event::Key {
        key: Key::Q,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
}

/// True once the app asks the window to close (a command can take a frame).
fn sends_close(h: &mut App) -> bool {
    (0..10).any(|_| {
        h.step();
        sent(h, &ViewportCommand::Close)
    })
}

/// Exit asks the window to close; the window system answers with a close
/// event. True if the app then held the close back.
fn window_system_closes(h: &mut App) -> bool {
    let viewport = h.input_mut().viewports.entry(ViewportId::ROOT).or_default();
    viewport.events.push(ViewportEvent::Close);
    h.step();
    sent(h, &ViewportCommand::CancelClose)
}

fn asks(h: &App) -> bool {
    matches!(h.state().dialog, Some(Dialog::ConfirmClose { .. }))
}

fn cancel(h: &mut App) {
    frames(h);
    h.get_by_label("Cancel").click();
    settle(h);
}

/// After Cancel nothing has closed and nothing is waiting to close.
fn nothing_closed(h: &App) {
    assert_eq!(h.state().tabs.len(), 1);
    assert!(!h.state().quitting);
    assert!(h.state().dialog.is_none());
}

#[test]
fn ctrl_q_asks_and_cancel_keeps_the_picture() {
    let mut h = edited();
    ctrl_q(&mut h);
    assert!(sends_close(&mut h), "Ctrl+Q asks to close");
    assert!(window_system_closes(&mut h), "the close is held back");
    frames(&mut h);
    assert!(asks(&h), "Save changes? is shown");
    cancel(&mut h);
    nothing_closed(&h);
}

#[test]
fn file_exit_asks_and_cancel_keeps_the_picture() {
    let mut h = edited();
    h.get_by_label("File").click();
    frames(&mut h);
    h.get_by_label("Exit Ctrl+Q").click();
    assert!(sends_close(&mut h), "Exit asks to close");
    assert!(window_system_closes(&mut h), "the close is held back");
    frames(&mut h);
    assert!(asks(&h), "Save changes? is shown");
    cancel(&mut h);
    nothing_closed(&h);
}

#[test]
fn ctrl_w_asks_and_cancel_keeps_the_tab() {
    let mut h = edited();
    h.key_press_modifiers(Modifiers::COMMAND, Key::W);
    settle(&mut h);
    assert!(asks(&h), "Save changes? is shown");
    cancel(&mut h);
    nothing_closed(&h);
}

#[test]
fn a_tabs_close_button_asks_and_cancel_keeps_the_tab() {
    let mut h = edited();
    let name = h.state().tabs[0].name.clone();
    h.get_by_label(&format!("Close {name}")).click();
    settle(&mut h);
    assert!(asks(&h), "Save changes? is shown");
    cancel(&mut h);
    nothing_closed(&h);
}

#[test]
fn close_all_asks_and_cancel_keeps_the_tab() {
    let mut h = edited();
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::ALT, Key::W);
    settle(&mut h);
    assert!(asks(&h), "Save changes? is shown");
    cancel(&mut h);
    nothing_closed(&h);
}

#[test]
fn a_saved_picture_closes_without_asking_on_every_path() {
    let mut h = with_document(100, 80);
    h.key_press_modifiers(Modifiers::COMMAND, Key::W);
    settle(&mut h);
    assert!(!asks(&h));
    assert!(h.state().tabs.is_empty(), "Ctrl+W closed the unedited tab");
    ctrl_q(&mut h);
    assert!(sends_close(&mut h));
    assert!(!window_system_closes(&mut h), "nothing to ask about");
}
