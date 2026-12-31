//! Screen modes, hidden panels, Quick Compare, the task bar and the size of
//! the interface.

use egui::Context;

use super::Command;
use crate::app::PhotogonApp;
use crate::canvas::compare::Compare;
use crate::dialogs::{CustomizeMenus, Dialog, EditToolbar, ShortcutList, ToolKeys};
use crate::settings::{SCALE_MAX, SCALE_MIN, SCALE_STEP};
use crate::workspace::screen::ScreenMode;

pub fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    match command {
        // Comparing needs a picture, and nothing may be changing it.
        C::QuickCompare => {
            app.workspace.compare.is_some()
                || (app.tab().is_some() && app.preview.is_none() && app.transform.is_none())
        }
        C::TileSideBySide | C::TileStacked => {
            app.other_tab_for_split().is_some() && app.tab().is_some_and(|t| !t.detached)
        }
        C::SecondView | C::NewViewWindow => app.tab().is_some_and(|t| !t.detached),
        C::SinglePane => app.workspace.windows.split.is_some(),
        C::TabToWindow => app.tab().is_some_and(|t| !t.detached),
        C::TabToMain => app.tab().is_some_and(|t| t.detached),
        C::UiLarger => app.settings.ui_scale < SCALE_MAX - 0.001,
        C::UiSmaller => app.settings.ui_scale > SCALE_MIN + 0.001,
        C::UiReset => (app.settings.ui_scale - 1.0).abs() > 0.001,
        _ => true,
    }
}

/// The interface size one step up or down, kept inside the limits and on the
/// step grid so that repeated presses land on tidy percentages.
pub fn scaled(current: f32, up: bool) -> f32 {
    let steps = (current / SCALE_STEP).round() + if up { 1.0 } else { -1.0 };
    (steps * SCALE_STEP).clamp(SCALE_MIN, SCALE_MAX)
}

impl PhotogonApp {
    pub(super) fn run_interface_command(&mut self, ctx: &Context, command: Command) {
        use Command as C;
        match command {
            C::CycleScreenMode => {
                let next = self.workspace.screen.mode.next();
                self.set_screen_mode(ctx, next);
            }
            C::ScreenStandard => self.set_screen_mode(ctx, ScreenMode::Standard),
            C::ScreenFullMenus => self.set_screen_mode(ctx, ScreenMode::FullWithMenus),
            C::ScreenFull => self.set_screen_mode(ctx, ScreenMode::Full),
            C::HidePanels => self.toggle_hide_all(),
            C::HideSidePanels => self.toggle_hide_panels(),
            C::QuickCompare => self.toggle_compare(),
            C::TileSideBySide => self.tile_with_other(true),
            C::TileStacked => self.tile_with_other(false),
            C::SecondView => self.split_same_picture(true),
            C::NewViewWindow => self.open_view_window(),
            C::SinglePane => self.end_split(),
            C::TabToWindow => self.detach_tab(self.current),
            C::TabToMain => self.dock_tab(self.current),
            C::ContextTaskBar => self.settings.look.task_bar = !self.settings.look.task_bar,
            C::UiLarger => self.settings.ui_scale = scaled(self.settings.ui_scale, true),
            C::UiSmaller => self.settings.ui_scale = scaled(self.settings.ui_scale, false),
            C::UiReset => self.settings.ui_scale = 1.0,
            C::EditToolbar => self.dialog = Some(Dialog::EditToolbar(EditToolbar::new(self))),
            C::ColorSettings => {
                let now = self.settings.color.clone();
                let dialog = crate::color_settings::ColorDialog::new(now);
                self.dialog = Some(Dialog::ColorSettings(Box::new(dialog)));
            }
            C::ShortcutList => self.dialog = Some(Dialog::ShortcutList(ShortcutList::default())),
            C::SaveTestReport => {
                let report = crate::report::ReportDialog::new(self, ctx);
                self.dialog = Some(Dialog::Report(report));
            }
            C::CheckForUpdates => self.look_for_update(ctx, true),
            C::AboutPhotogon => self.dialog = Some(Dialog::About),
            C::ToolKeys => self.dialog = Some(Dialog::ToolKeys(ToolKeys::default())),
            C::CustomizeMenus => {
                self.dialog = Some(Dialog::CustomizeMenus(CustomizeMenus::new(self)));
            }
            _ => {}
        }
    }

    fn toggle_compare(&mut self) {
        if self.workspace.compare.take().is_none()
            && let Some(tab) = self.tab()
        {
            self.workspace.compare = Some(Compare::new(tab.id, &tab.opened, &tab.doc));
        }
    }
}
