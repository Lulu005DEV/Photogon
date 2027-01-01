//! What the system hands to a Photogon that is already running: on a Mac, the
//! files of a double click in the Finder or a drop on the Dock, and Quit in
//! the Dock's menu. On the other systems files come with the start instead.

use std::path::PathBuf;

use egui::{Context, ViewportCommand};

use crate::app::PhotogonApp;

#[derive(Clone, Debug, PartialEq)]
pub enum Arrival {
    Open(Vec<PathBuf>),
    Quit,
}

/// Hands over what came since it was last asked.
pub type Source = Box<dyn Fn() -> Vec<Arrival>>;

impl PhotogonApp {
    pub(crate) fn take_arrivals(&mut self, ctx: &Context) {
        let all = self.arrivals.as_ref().map(|ask| ask()).unwrap_or_default();
        for arrival in all {
            match arrival {
                Arrival::Open(paths) => {
                    // The window may be down in the Dock.
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                    self.open_paths(ctx, paths);
                }
                // The same way as the button of the window, which asks about
                // unsaved work.
                Arrival::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
    }
}
