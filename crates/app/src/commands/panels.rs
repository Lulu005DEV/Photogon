//! The commands that open and close a panel from the keyboard.

use super::Command;
use crate::app::PhotogonApp;
use crate::workspace::layout::PanelId;

/// The panel a command opens and closes.
pub fn panel_of(command: Command) -> Option<PanelId> {
    Some(match command {
        Command::PanelBrushSettings => PanelId::BrushSettings,
        Command::PanelColor => PanelId::Colour,
        Command::PanelLayers => PanelId::Layers,
        Command::PanelInfo => PanelId::Info,
        Command::PanelActions => PanelId::Actions,
        _ => return None,
    })
}

impl PhotogonApp {
    pub(super) fn run_panel_command(&mut self, command: Command) {
        if let Some(id) = panel_of(command) {
            self.toggle_panel(id);
        }
    }
}
