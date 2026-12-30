//! Switching, saving and resetting workspaces, and opening panels.

use super::layout::PanelId;
use super::presets::{ESSENTIALS, Workspaces};
use crate::app::PhotogonApp;

impl PhotogonApp {
    /// Puts the panels where a workspace keeps them.
    pub fn use_workspace(&mut self, name: &str) -> bool {
        let Some(layout) = self.settings.workspaces.layout_of(name) else {
            return false;
        };
        self.settings.layout = layout.sanitised();
        self.settings.workspaces.current = name.to_owned();
        self.workspace.flyout = None;
        true
    }

    /// Keeps the panels as they are now under `name`.
    pub fn save_workspace(&mut self, name: &str) -> bool {
        let layout = self.settings.layout.clone();
        self.settings.workspaces.save(name, &layout)
    }

    /// Removes a saved workspace; if it was in use, Essentials takes over.
    pub fn delete_workspace(&mut self, name: &str) {
        let was_current = self.settings.workspaces.current == name;
        if self.settings.workspaces.delete(name) && was_current {
            self.use_workspace(ESSENTIALS);
        }
    }

    /// Puts the workspace in use back as it was saved (or shipped).
    pub fn reset_workspace(&mut self) {
        let name = self.settings.workspaces.current.clone();
        self.use_workspace(&name);
    }

    /// True if the panels differ from the workspace in use.
    pub fn workspace_changed(&self) -> bool {
        let w: &Workspaces = &self.settings.workspaces;
        w.layout_of(&w.current)
            .is_some_and(|l| l.sanitised() != self.settings.layout)
    }

    /// Brings a panel to the front, wherever it is: its tab is chosen, or it
    /// opens beside its icon, or it comes back from being closed.
    pub fn open_panel(&mut self, id: PanelId) {
        let layout = &mut self.settings.layout;
        layout.show(id);
        let icon = layout
            .find(id)
            .is_some_and(|(spot, _)| layout.is_icon(spot));
        self.workspace.flyout = if icon {
            Some(id)
        } else {
            self.workspace.scroll_to_panel = Some(id);
            None
        };
    }

    /// Whether the panel's contents are on screen now.
    pub fn panel_visible(&self, id: PanelId) -> bool {
        self.workspace.screen.panels()
            && (self.workspace.flyout == Some(id) || self.settings.layout.is_front(id))
    }

    /// What the Window menu and the panel shortcuts do: bring a panel to the
    /// front, or put it away if it is there already.
    pub fn toggle_panel(&mut self, id: PanelId) {
        if !self.workspace.screen.panels() {
            // Tab had hidden every panel; bring them back with this one.
            let screen = &mut self.workspace.screen;
            (screen.hide_all, screen.hide_panels) = (false, false);
            self.open_panel(id);
        } else if self.workspace.flyout == Some(id) {
            self.workspace.flyout = None;
        } else if self.settings.layout.is_front(id) {
            self.settings.layout.hide(id);
        } else {
            self.open_panel(id);
        }
    }
}
