//! Keyboard shortcuts as the user has set them.

use std::collections::BTreeMap;

use egui::{Key, KeyboardShortcut, Modifiers};

use crate::commands::Command;

/// The shortcut of every command: the defaults with the user's changes.
#[derive(Clone, Debug)]
pub struct Keymap {
    bindings: Vec<Vec<KeyboardShortcut>>,
}

impl Default for Keymap {
    fn default() -> Self {
        let bindings = Command::ALL
            .iter()
            .map(|c| c.shortcuts().to_vec())
            .collect();
        Self { bindings }
    }
}

/// "Ctrl+Shift+D", with modifiers in a fixed order.
pub fn encode(s: &KeyboardShortcut) -> String {
    let m = s.modifiers;
    let mut text = String::new();
    for (on, name) in [(m.command, "Ctrl+"), (m.alt, "Alt+"), (m.shift, "Shift+")] {
        if on {
            text.push_str(name);
        }
    }
    text + s.logical_key.name()
}

/// The inverse of `encode`. `None` for anything it does not understand.
pub fn decode(text: &str) -> Option<KeyboardShortcut> {
    let mut modifiers = Modifiers::NONE;
    let mut rest = text;
    loop {
        if let Some(r) = rest.strip_prefix("Ctrl+") {
            // Modifiers::COMMAND is how the default table writes Ctrl.
            modifiers.command = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("Alt+") {
            modifiers.alt = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("Shift+") {
            modifiers.shift = true;
            rest = r;
        } else {
            break;
        }
    }
    Some(KeyboardShortcut::new(modifiers, Key::from_name(rest)?))
}

/// True if saving and reading this shortcut gives it back.
pub fn survives_saving(s: &KeyboardShortcut) -> bool {
    decode(&encode(s)).is_some_and(|back| back == *s)
}

impl Command {
    /// A stable name for the settings file.
    pub fn id(self) -> String {
        format!("{self:?}")
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|c| c.id() == id)
    }
}

impl Keymap {
    /// Defaults with the saved changes applied. Unknown commands and shortcuts
    /// are ignored, so a settings file from another version still loads.
    pub fn from_saved(saved: &BTreeMap<String, Vec<String>>) -> Self {
        let mut map = Self::default();
        for (id, list) in saved {
            if let Some(command) = Command::from_id(id) {
                map.bindings[command as usize] = list.iter().filter_map(|s| decode(s)).collect();
            }
        }
        map
    }

    /// Only the commands whose shortcuts differ from the defaults.
    pub fn to_saved(&self) -> BTreeMap<String, Vec<String>> {
        Command::ALL
            .iter()
            .filter(|&&c| self.bindings[c as usize] != c.shortcuts())
            .map(|&c| {
                (
                    c.id(),
                    self.bindings[c as usize].iter().map(encode).collect(),
                )
            })
            .collect()
    }

    pub fn shortcuts(&self, command: Command) -> &[KeyboardShortcut] {
        &self.bindings[command as usize]
    }

    /// The shortcut menus show.
    pub fn first(&self, command: Command) -> Option<&KeyboardShortcut> {
        self.shortcuts(command).first()
    }

    /// Every binding with the command it triggers.
    pub fn table(&self) -> Vec<(KeyboardShortcut, Command)> {
        Command::ALL
            .iter()
            .flat_map(|&c| self.shortcuts(c).iter().map(move |&s| (s, c)))
            .collect()
    }

    /// Another command that already uses this shortcut.
    pub fn conflict(&self, shortcut: &KeyboardShortcut, except: Command) -> Option<Command> {
        Command::ALL
            .iter()
            .copied()
            .find(|&c| c != except && self.shortcuts(c).contains(shortcut))
    }

    /// Gives the command this one shortcut (or none), taking it from any other
    /// command that had it. Returns that command, if there was one.
    pub fn assign(
        &mut self,
        command: Command,
        shortcut: Option<KeyboardShortcut>,
    ) -> Option<Command> {
        let taken = shortcut.and_then(|s| self.conflict(&s, command));
        if let (Some(s), Some(other)) = (shortcut, taken) {
            self.bindings[other as usize].retain(|b| *b != s);
        }
        self.bindings[command as usize] = shortcut.into_iter().collect();
        taken
    }

    pub fn reset(&mut self, command: Command) {
        self.bindings[command as usize] = command.shortcuts().to_vec();
    }
}
