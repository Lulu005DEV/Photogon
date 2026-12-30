//! Shortcut matching where modifiers must be exactly as bound.
//!
//! egui's own matching ignores an extra Shift or Alt, which is why Ctrl+Shift+D
//! and Ctrl+D had to be checked in a careful order. Here Ctrl+Shift+D is simply
//! a different key from Ctrl+D, so each can be bound on its own and a combination
//! nobody bound does nothing.

use egui::{Event, InputState, Key, KeyboardShortcut, Modifiers};

/// The key as shortcuts name it. With Shift held some keyboards report the
/// character above it: "}" for Shift+].
fn unshifted(key: Key, held: Modifiers) -> Key {
    match key {
        Key::OpenCurlyBracket => Key::OpenBracket,
        Key::CloseCurlyBracket => Key::CloseBracket,
        Key::Plus if held.shift && !held.command => Key::Equals,
        other => other,
    }
}

/// Whether a key press with `held` modifiers is exactly `shortcut`.
pub fn matches(key: Key, held: Modifiers, shortcut: &KeyboardShortcut) -> bool {
    let key = unshifted(key, held);
    if key != shortcut.logical_key {
        return false;
    }
    let mut held = held;
    // Plus needs Shift on many keyboards, so Ctrl+Plus must still work.
    if key == Key::Plus {
        held.shift = false;
    }
    // Cmd+Tab belongs to the Mac: documents are gone through with Ctrl+Tab.
    if key == Key::Tab && held.ctrl {
        held.command = true;
        held.ctrl = !cfg!(target_os = "macos");
    }
    held.matches_exact(shortcut.modifiers)
}

/// Whether a key press triggers `shortcut`, without using it up.
pub fn pressed(input: &InputState, shortcut: &KeyboardShortcut) -> bool {
    input.events.iter().any(|event| {
        matches!(
            event,
            Event::Key { key, modifiers, pressed: true, .. }
                if matches(*key, *modifiers, shortcut)
        )
    })
}

/// Removes the key presses that trigger `shortcut` and says if there were any.
pub fn consume(input: &mut InputState, shortcut: &KeyboardShortcut) -> bool {
    let before = input.events.len();
    input.events.retain(|event| {
        !matches!(
            event,
            Event::Key { key, modifiers, pressed: true, .. }
                if matches(*key, *modifiers, shortcut)
        )
    });
    input.events.len() != before
}
