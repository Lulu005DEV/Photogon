//! Screen modes and hidden panels. None of this is saved: a new window starts
//! in the standard screen with everything showing.

use egui::{Context, ViewportCommand};

use super::layout::Side;
use crate::app::PhotogonApp;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScreenMode {
    /// The window as the system gives it.
    #[default]
    Standard,
    /// The window fills the screen; the menu bar stays.
    FullWithMenus,
    /// The window fills the screen with nothing but the picture on black.
    /// Tab brings the tools and panels in and out; Escape or F goes back.
    Full,
}

impl ScreenMode {
    pub const ALL: [Self; 3] = [Self::Standard, Self::FullWithMenus, Self::Full];

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard Screen Mode",
            Self::FullWithMenus => "Full Screen Mode with Menu Bar",
            Self::Full => "Full Screen Mode",
        }
    }

    /// What F does next.
    pub fn next(self) -> Self {
        match self {
            Self::Standard => Self::FullWithMenus,
            Self::FullWithMenus => Self::Full,
            Self::Full => Self::Standard,
        }
    }

    pub fn is_full_screen(self) -> bool {
        self != Self::Standard
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Screen {
    pub mode: ScreenMode,
    /// Tab: tools, options bar, tabs and every panel out of the way.
    pub hide_all: bool,
    /// What `hide_all` was before Full Screen Mode set it.
    kept: bool,
    /// Shift+Tab: only the panels (docked and floating).
    pub hide_panels: bool,
    /// Tab also tells egui to move keyboard focus to the first widget, which
    /// would then swallow the next shortcut. Set when a Tab command ran, so
    /// the focus is let go at the end of the frame.
    pub release_focus: bool,
    /// Hidden tools (left) and panels (right) that show for as long as the
    /// pointer is with them, after it touched that edge of the screen.
    pub peek: [bool; 2],
    /// The room for the picture is about to change because of that; the
    /// picture stays where it is.
    pub hold_still: bool,
}

impl Screen {
    pub fn menu_bar(&self) -> bool {
        self.mode != ScreenMode::Full
    }

    pub fn tool_strip(&self) -> bool {
        !self.hide_all || self.peek[0]
    }

    /// Whether the docked panels of a side show.
    pub fn dock(&self, side: Side) -> bool {
        self.panels() || self.peek[usize::from(side == Side::Right)]
    }

    pub fn options_bar(&self) -> bool {
        !self.hide_all
    }

    pub fn tabs(&self) -> bool {
        !self.hide_all && self.mode == ScreenMode::Standard
    }

    pub fn status_bar(&self) -> bool {
        self.mode == ScreenMode::Standard
    }

    pub fn panels(&self) -> bool {
        !self.hide_all && !self.hide_panels
    }
}

const FULL_NOTE: &str = "Tab shows and hides the tools and panels, and so does touching a side of the \
                         screen. F or Esc leaves full screen.";

/// How near to the edge the pointer must come, and how far from the panels
/// it may go before they hide again.
const TOUCH: f32 = 2.0;
const LEAVE: f32 = 16.0;

impl PhotogonApp {
    /// Shows hidden tools and panels while the pointer is at their edge.
    pub fn peek_at_edges(&mut self, ctx: &Context) {
        let busy = ctx.input(|i| i.pointer.any_down())
            || egui::Popup::is_any_open(ctx)
            || self.workspace.flyout.is_some();
        let (canvas, all) = (self.workspace.geometry.canvas, ctx.content_rect());
        let screen = &mut self.workspace.screen;
        let was = screen.peek;
        if !screen.hide_all && !screen.hide_panels {
            screen.peek = [false; 2];
            return;
        }
        let Some(at) = ctx.pointer_latest_pos().filter(|_| !busy) else {
            return;
        };
        screen.peek = [
            at.x <= all.left() + TOUCH || (was[0] && at.x < canvas.left() + LEAVE),
            at.x >= all.right() - TOUCH || (was[1] && at.x > canvas.right() - LEAVE),
        ];
        screen.hold_still |= screen.peek != was;
    }

    pub fn set_screen_mode(&mut self, ctx: &Context, mode: ScreenMode) {
        let was = self.workspace.screen.mode.is_full_screen();
        let screen = &mut self.workspace.screen;
        if screen.mode != mode && ScreenMode::Full == mode {
            (screen.kept, screen.hide_all) = (screen.hide_all, true);
            self.notice(FULL_NOTE);
        } else if self.workspace.screen.mode == ScreenMode::Full && mode != ScreenMode::Full {
            self.workspace.screen.hide_all = self.workspace.screen.kept;
        }
        self.workspace.screen.mode = mode;
        if was != mode.is_full_screen() {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(mode.is_full_screen()));
        }
    }

    /// Puts the interface size from the settings into effect.
    pub fn apply_interface_size(&mut self, ctx: &Context) {
        // The size is ours to set; egui's own Ctrl +/- would fight it.
        ctx.options_mut(|o| {
            o.zoom_with_keyboard = false;
            // Ctrl with the wheel scrolls the picture sideways (see
            // `canvas::navigate`), so egui must not take it for a zoom.
            o.input_options.zoom_modifier = egui::Modifiers::NONE;
        });
        let wanted = self.settings.ui_scale;
        if (ctx.zoom_factor() - wanted).abs() > 0.001 {
            ctx.set_zoom_factor(wanted);
        }
    }

    pub fn toggle_hide_all(&mut self) {
        self.workspace.screen.hide_all = !self.workspace.screen.hide_all;
        self.workspace.screen.release_focus = true;
    }

    pub fn toggle_hide_panels(&mut self) {
        self.workspace.screen.hide_panels = !self.workspace.screen.hide_panels;
        self.workspace.screen.release_focus = true;
    }

    /// At the end of a frame: lets go of the focus egui gave to a widget
    /// because Tab was pressed.
    pub fn release_tab_focus(&mut self, ctx: &Context) {
        if std::mem::take(&mut self.workspace.screen.release_focus) {
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f_cycles_through_the_three_modes_and_back() {
        let mut m = ScreenMode::Standard;
        let mut seen = Vec::new();
        for _ in 0..3 {
            m = m.next();
            seen.push(m);
        }
        assert_eq!(
            seen,
            [
                ScreenMode::FullWithMenus,
                ScreenMode::Full,
                ScreenMode::Standard
            ]
        );
    }

    #[test]
    fn the_full_modes_hide_the_tabs_and_the_status_bar() {
        let mut s = Screen::default();
        assert!(s.menu_bar() && s.tabs() && s.panels() && s.status_bar());
        s.mode = ScreenMode::FullWithMenus;
        assert!(s.menu_bar() && !s.tabs() && s.panels() && !s.status_bar());
        s.mode = ScreenMode::Full;
        assert!(!s.menu_bar() && !s.tabs() && !s.status_bar());
        s.hide_all = true;
        assert!(!s.tool_strip() && !s.options_bar() && !s.panels());
    }
}
