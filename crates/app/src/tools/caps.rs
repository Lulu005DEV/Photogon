//! Caps Lock: while it is on, the pointers of the tools change between the
//! usual ones and a crosshair.

use egui::Context;
#[cfg(not(target_os = "macos"))]
use egui::{Event, Key};

use crate::app::PhotogonApp;

/// Keeps track of Caps Lock. A Mac is asked; the other systems only tell of
/// the key going down, so a letter typed with it or without it puts right
/// what was missed while another program was in front.
pub fn watch(app: &mut PhotogonApp, ctx: &Context) {
    #[cfg(target_os = "macos")]
    {
        let _ = ctx;
        app.tools.caps = crate::mac::caps_lock();
    }
    #[cfg(not(target_os = "macos"))]
    ctx.input(|i| {
        for event in &i.events {
            match event {
                Event::Key {
                    key: Key::CapsLock,
                    pressed: true,
                    repeat: false,
                    ..
                } => app.tools.caps = !app.tools.caps,
                Event::Text(text) => {
                    app.tools.caps = told_by(text, i.modifiers.shift).unwrap_or(app.tools.caps);
                }
                _ => {}
            }
        }
    });
}

/// What a typed letter says about Caps Lock, which Shift undoes.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn told_by(text: &str, shift: bool) -> Option<bool> {
    let mut letters = text.chars();
    let (letter, None) = (letters.next()?, letters.next()) else {
        return None;
    };
    (letter.is_uppercase() != letter.is_lowercase()).then_some(letter.is_uppercase() != shift)
}

#[cfg(test)]
mod tests {
    use super::told_by;

    #[test]
    fn a_letter_tells_whether_caps_lock_is_on() {
        assert_eq!(told_by("b", false), Some(false));
        assert_eq!(told_by("B", false), Some(true));
        assert_eq!(told_by("B", true), Some(false));
        assert_eq!(told_by("b", true), Some(true));
        assert_eq!(told_by("É", false), Some(true));
        for silent in ["", "4", "[", "Ab", "あ"] {
            assert_eq!(told_by(silent, false), None, "{silent}");
        }
    }
}
