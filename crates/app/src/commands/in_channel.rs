//! Which commands work on a channel that is open by itself, and going back to
//! the picture for the others.

use photogon_core::doc::ChannelId;

use super::Command;
use crate::app::PhotogonApp;

/// Commands that work on the open channel. All others are about the picture.
fn stays(command: Command) -> bool {
    use Command as C;
    matches!(
        command,
        effect_commands!()
            | select_more_commands!()
            | transform_commands!()
            | guide_commands!()
            | interface_commands!()
            | panel_commands!()
    ) || matches!(
        command,
        C::Undo
            | C::Redo
            | C::ToggleLastState
            | C::Fade
            | C::LastFilter
            | C::Invert
            | C::Cut
            | C::Copy
            | C::Paste
            | C::PasteInPlace
            | C::Clear
            | C::FillForeground
            | C::FillBackground
            | C::FillDialog
            | C::StrokeDialog
            | C::SelectAll
            | C::Deselect
            | C::InvertSelection
            | C::Feather
            | C::Expand
            | C::Contract
            | C::FreeTransform
            | C::ZoomIn
            | C::ZoomOut
            | C::ZoomFit
            | C::ZoomActual
            | C::ZoomDouble
            | C::ZoomLayers
            | C::PrintSize
            | C::ViewFlip
            | C::CommandSearch
            | C::Preferences
            | C::NewSnapshot
            | C::QuickMask
    )
}

impl PhotogonApp {
    /// Goes back to the picture before a command that is about it. False if
    /// that has to wait for work in the background.
    pub(crate) fn leave_channel_for(&mut self, command: Command) -> bool {
        let open = self.tab().is_some_and(|t| t.channel_edit.is_some());
        if !open || stays(command) {
            return true;
        }
        self.leave_channel()
    }

    pub(crate) fn leave_channel(&mut self) -> bool {
        if self.tab().is_none_or(|t| t.channel_edit.is_none()) {
            return true;
        }
        if self.jobs.is_busy() {
            self.status = "Still at work on this channel.".into();
            return false;
        }
        self.end_sessions();
        if let Some(tab) = self.tab_mut() {
            tab.close_channel();
        }
        self.tools.reset();
        self.thumbnails = Default::default();
        true
    }

    /// Opens a channel of the front picture by itself.
    pub(crate) fn enter_channel(&mut self, id: ChannelId) {
        if !self.leave_channel() {
            return;
        }
        self.end_sessions();
        self.tools.reset();
        self.thumbnails = Default::default();
        if let Some(tab) = self.tab_mut() {
            tab.open_channel(id);
        }
    }
}
