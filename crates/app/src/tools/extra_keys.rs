//! Extra tool keys: pressing the key chooses that tool straight away. The
//! letters that start tool groups (V, M, L ...) keep doing that, so nothing
//! that worked before stops working.

use egui::{Key, Modifiers};

use super::Tool;
use crate::settings::{Keymap, Settings};

/// Why a key cannot be given to a tool, or `None` if it can.
pub fn refusal(key: Key, keymap: &Keymap) -> Option<String> {
    // Commands win over tool keys, so a key a command has is not free.
    if let Some((_, command)) = keymap
        .table()
        .into_iter()
        .find(|(s, _)| s.modifiers == Modifiers::NONE && s.logical_key == key)
    {
        return Some(format!("That key runs {}.", command.label()));
    }
    fixed_refusal(key).map(str::to_owned)
}

fn fixed_refusal(key: Key) -> Option<&'static str> {
    use Key as K;
    match key {
        K::D | K::X => Some("D and X swap and reset the colors."),
        K::F => Some("F changes the screen mode."),
        K::OpenBracket | K::CloseBracket | K::OpenCurlyBracket | K::CloseCurlyBracket => {
            Some("The bracket keys change the brush size.")
        }
        K::Num0
        | K::Num1
        | K::Num2
        | K::Num3
        | K::Num4
        | K::Num5
        | K::Num6
        | K::Num7
        | K::Num8
        | K::Num9 => Some("The number keys set opacity."),
        K::ArrowUp | K::ArrowDown | K::ArrowLeft | K::ArrowRight => Some("Arrows nudge."),
        K::Enter | K::Escape | K::Backspace | K::Delete | K::Tab | K::Space => {
            Some("That key already has a job.")
        }
        // Photoshop has no group on N, so it can be had.
        K::N => None,
        k if Tool::ALL.iter().any(|t| t.key() == Some(k)) => {
            Some("That letter already starts a group of tools.")
        }
        k if k.name().len() > 1 => Some("Only letters are offered."),
        _ => None,
    }
}

/// The letters that can be given out.
pub fn available(keymap: &Keymap) -> Vec<Key> {
    Key::ALL
        .iter()
        .copied()
        .filter(|&k| k.name().len() == 1 && k.name().chars().all(|c| c.is_ascii_alphabetic()))
        .filter(|&k| refusal(k, keymap).is_none())
        .collect()
}

pub fn key_of(settings: &Settings, tool: Tool) -> Option<Key> {
    settings
        .tool_keys
        .get(tool.label())
        .and_then(|name| Key::from_name(name))
}

/// The tool a key was given to.
pub fn tool_for(settings: &Settings, key: Key) -> Option<Tool> {
    settings
        .tool_keys
        .iter()
        .find(|(_, name)| Key::from_name(name) == Some(key))
        .and_then(|(label, _)| Tool::from_label(label))
}

/// Gives `key` to `tool`, taking it from whichever tool had it.
pub fn assign(
    settings: &mut Settings,
    keymap: &Keymap,
    tool: Tool,
    key: Key,
) -> Result<(), String> {
    if let Some(why) = refusal(key, keymap) {
        return Err(why);
    }
    settings
        .tool_keys
        .retain(|_, name| Key::from_name(name) != Some(key));
    settings
        .tool_keys
        .insert(tool.label().to_owned(), key.name().to_owned());
    Ok(())
}

pub fn clear(settings: &mut Settings, tool: Tool) {
    settings.tool_keys.remove(tool.label());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_letters_and_busy_keys_are_refused_and_free_letters_are_offered() {
        let keymap = Keymap::default();
        for k in [
            Key::V,
            Key::B,
            Key::D,
            Key::F,
            Key::Num5,
            Key::Enter,
            Key::Q,
        ] {
            assert!(refusal(k, &keymap).is_some(), "{k:?}");
        }
        let free = available(&keymap);
        assert!(free.contains(&Key::N) && !free.contains(&Key::K));
        assert!(!free.contains(&Key::Q), "Q is Quick Mask");
        assert!(!free.contains(&Key::V) && !free.contains(&Key::D));
    }

    #[test]
    fn a_key_goes_to_one_tool_at_a_time() {
        let mut s = Settings::default();
        let keymap = Keymap::default();
        assert_eq!(assign(&mut s, &keymap, Tool::Lasso, Key::N), Ok(()));
        assert_eq!(tool_for(&s, Key::N), Some(Tool::Lasso));
        assert_eq!(assign(&mut s, &keymap, Tool::Wand, Key::N), Ok(()));
        assert_eq!(tool_for(&s, Key::N), Some(Tool::Wand));
        assert_eq!(key_of(&s, Tool::Lasso), None, "the first tool lost it");
        assert!(assign(&mut s, &keymap, Tool::Wand, Key::V).is_err());
        assert!(assign(&mut s, &keymap, Tool::Wand, Key::Q).is_err());
        clear(&mut s, Tool::Wand);
        assert_eq!(tool_for(&s, Key::N), None);
    }
}
