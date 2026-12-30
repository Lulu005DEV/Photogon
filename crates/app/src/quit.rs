//! Closing the window must not throw away unsaved work.

use egui::{Context, ViewportCommand};

use crate::app::PhotogonApp;
use crate::session::Tab;

impl PhotogonApp {
    /// Holds the window open while work is unsaved or still being written,
    /// then asks about each unsaved document in turn.
    pub(crate) fn guard_quit(&mut self, ctx: &Context) {
        if ctx.input(|i| i.viewport().close_requested()) {
            // Typed text counts as work, so commit it before looking.
            self.end_sessions();
            for tab in &mut self.tabs {
                tab.close_channel();
            }
            if self.jobs.is_busy() || self.tabs.iter().any(Tab::modified) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.quitting = true;
                self.dialog = None;
            }
        }
        let waiting = self.dialog.is_some() || !self.requests.is_empty() || self.jobs.is_busy();
        if !self.quitting || waiting {
            return;
        }
        match self.tabs.iter().position(Tab::modified) {
            Some(index) => {
                self.switch_to(index);
                self.request_close(index);
            }
            None => {
                self.quitting = false;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}
