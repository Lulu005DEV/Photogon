//! Commands the person chose to hide from the menus. A hidden command still
//! works from its shortcut and from command search.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::commands::Command;

/// Commands that can never be hidden, so a mistake cannot lock the way back.
pub const PROTECTED: [Command; 6] = [
    Command::CommandSearch,
    Command::Preferences,
    Command::Quit,
    Command::CustomizeMenus,
    Command::ShortcutList,
    Command::AboutPhotogon,
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuPrefs {
    /// `Command::id` of each hidden command.
    pub hidden: BTreeSet<String>,
}

impl MenuPrefs {
    pub fn is_hidden(&self, command: Command) -> bool {
        !PROTECTED.contains(&command) && self.hidden.contains(&command.id())
    }

    pub fn set_hidden(&mut self, command: Command, hide: bool) {
        if PROTECTED.contains(&command) {
            return;
        }
        if hide {
            self.hidden.insert(command.id());
        } else {
            self.hidden.remove(&command.id());
        }
    }

    /// Drops names that no longer belong to a command.
    pub fn sanitised(mut self) -> Self {
        self.hidden.retain(|id| Command::from_id(id).is_some());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hiding_and_showing_work_and_protected_commands_stay() {
        let mut p = MenuPrefs::default();
        p.set_hidden(Command::Save, true);
        assert!(p.is_hidden(Command::Save));
        p.set_hidden(Command::Save, false);
        assert!(!p.is_hidden(Command::Save));
        for c in PROTECTED {
            p.set_hidden(c, true);
            assert!(!p.is_hidden(c), "{} cannot be hidden", c.label());
        }
    }

    #[test]
    fn unknown_names_from_another_version_are_dropped() {
        let mut p = MenuPrefs::default();
        p.hidden.insert("NotACommand".into());
        p.set_hidden(Command::Open, true);
        let p = p.sanitised();
        assert_eq!(p.hidden.len(), 1);
    }
}
