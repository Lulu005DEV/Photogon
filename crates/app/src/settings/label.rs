//! How a shortcut is written for people: `Ctrl+]`, not `Ctrl+CloseBracket`.

use egui::{Context, Key, KeyboardShortcut};

/// The key as it is printed on a keyboard, for punctuation keys.
fn glyph(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::OpenBracket => "[",
        Key::CloseBracket => "]",
        Key::Comma => ",",
        Key::Period => ".",
        Key::Slash => "/",
        Key::Backslash => "\\",
        Key::Semicolon => ";",
        Key::Equals => "=",
        Key::Plus => "+",
        Key::Minus => "-",
        Key::Backtick => "`",
        _ => return None,
    })
}

/// The shortcut with its modifiers named by egui and punctuation keys as symbols.
pub fn shortcut_text(ctx: &Context, shortcut: &KeyboardShortcut) -> String {
    let text = ctx.format_shortcut(shortcut);
    let Some(symbol) = glyph(shortcut.logical_key) else {
        return text;
    };
    match text.strip_suffix(shortcut.logical_key.name()) {
        Some(modifiers) => format!("{modifiers}{symbol}"),
        None => text,
    }
}

/// A hint that names keys, with the names they have on this computer: a Mac
/// has Cmd and Option where others have Ctrl and Alt.
pub fn keys(hint: &str) -> String {
    named(hint, cfg!(target_os = "macos"))
}

fn named(hint: &str, mac: bool) -> String {
    match mac {
        true => hint.replace("Ctrl", "Cmd").replace("Alt", "Option"),
        false => hint.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Modifiers;

    #[test]
    fn brackets_are_written_as_symbols() {
        let ctx = Context::default();
        let up = KeyboardShortcut::new(Modifiers::COMMAND, Key::CloseBracket);
        assert_eq!(shortcut_text(&ctx, &up), "Ctrl+]");
        let down = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::OpenBracket);
        assert_eq!(shortcut_text(&ctx, &down), "Ctrl+Shift+[");
    }

    #[test]
    fn hints_name_the_keys_of_the_computer() {
        let hint = "Fit (Ctrl+0), Alt-click";
        assert_eq!(named(hint, false), hint);
        assert_eq!(named(hint, true), "Fit (Cmd+0), Option-click");
    }

    #[test]
    fn ordinary_keys_keep_their_names() {
        let ctx = Context::default();
        let save = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
        assert_eq!(shortcut_text(&ctx, &save), "Ctrl+S");
        let delete = KeyboardShortcut::new(Modifiers::NONE, Key::Delete);
        assert_eq!(shortcut_text(&ctx, &delete), "Delete");
    }
}
