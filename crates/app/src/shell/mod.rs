//! The window layout around the canvas.

mod bars;
mod flyout;
mod hover;
pub mod progress;
pub mod status;
mod strip_foot;
mod tabs;
mod toolstrip;
mod windows;

use egui::{CentralPanel, Frame, Panel, Ui};

use crate::app::PhotogonApp;
use crate::tools::{self, Tool};
use crate::workspace::layout::Side;
use crate::{canvas, commands, dialogs, menus, panels, theme};

impl PhotogonApp {
    /// Draws the whole window.
    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // Delete and moved pixels leave the background colour on a Background.
        let paper = self.background;
        let mark = self.settings.view.gamut_mark.map(|v| f32::from(v) / 255.0);
        let quick = self.settings.view.quick_mask;
        for tab in &mut self.tabs {
            tab.proof.aids.quick_look = quick;
            tab.doc.paper = paper;
            tab.proof.gamut_mark = mark;
            tab.leave_mask_view();
        }
        self.checker.refresh(&ctx, &self.settings.view);
        crate::panels::set_font_preview(&ctx, self.settings.view.font_preview);
        self.apply_interface_size(&ctx);
        self.poll(&ctx);
        self.follow_recording();
        self.guard_quit(&ctx);
        tools::caps::watch(self, &ctx);
        self.tools.listing = egui::Popup::is_any_open(&ctx);
        if !self.is_in_a_window() {
            commands::handle_shortcuts(self, &ctx);
        }
        self.sync_brush();
        self.tick(&ctx);
        self.process_closing();
        self.handle_drops(&ctx);

        if crate::develop::show(self, ui)
            || crate::refining::show(self, ui)
            || crate::stage::show(self, ui)
        {
            dialogs::show(self, &ctx);
            crate::color_picker::show(self, &ctx);
            progress::show(self, &ctx);
            return;
        }

        // While a preview is on screen, nothing else may edit the document.
        // A waiting gradient is the exception: the tools, tabs and the
        // Gradients panel stay live, and the rest of the panels lock.
        let locked = self.preview.is_some() && self.gradient.is_none();
        let guard = move |ui: &mut Ui| {
            if locked {
                ui.disable();
            }
        };
        // The transform bar stays live so that it can apply or cancel.
        let transforming = self.transform.is_some();

        self.peek_at_edges(&ctx);
        let screen = self.workspace.screen;
        if screen.menu_bar() {
            Panel::top("menu").show(ui, |ui| menus::show(self, ui));
        }
        if screen.options_bar() {
            Panel::top("options").exact_size(34.0).show(ui, |ui| {
                if !transforming {
                    guard(ui);
                }
                bars::options(self, ui);
            });
        }
        if screen.status_bar() {
            Panel::bottom("status")
                .exact_size(24.0)
                .show(ui, |ui| status::show(self, ui));
        }
        if screen.tool_strip() {
            Panel::left("tools")
                .exact_size(toolstrip::width(self))
                .resizable(false)
                .show(ui, |ui| {
                    if !transforming {
                        guard(ui);
                    }
                    toolstrip::tool_strip(self, ui);
                });
        }
        tools::crop_view_move::follow(self);
        self.workspace.geometry.clear();
        panels::dock::reveal_requested(self, &ctx);
        for side in [Side::Left, Side::Right] {
            if screen.dock(side) {
                panels::dock::side(self, ui, side);
            }
        }
        if screen.tabs() {
            let strip = Frame::side_top_panel(ui.style()).fill(theme::strip());
            let tabs = Panel::top("tabs").exact_size(30.0).frame(strip);
            tabs.show(ui, |ui| {
                guard(ui);
                tabs::show(self, ui);
            });
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(theme::surround()))
            .show(ui, |ui| {
                self.workspace.geometry.canvas = ui.max_rect();
                canvas::show(self, ui)
            });

        self.follow_fill_color(&ctx);
        self.follow_recent_colors(&ctx);
        tools::sync_gradient(self, &ctx);
        tools::sync_paths(self);
        // Slider drags become one undo step when the button is released, and
        // the whole time the Color Picker is open counts as one change.
        if !ctx.input(|i| i.pointer.any_down())
            && !self.tools.pressed
            && self.tools.text.is_none()
            && !crate::color_picker::is_open(&ctx)
            && let Some(tab) = self.tab_mut()
        {
            tab.finish_gesture();
        }
        if !matches!(
            self.tools.current,
            Tool::Text | Tool::TypeMask | Tool::VerticalText | Tool::VerticalTypeMask
        ) {
            tools::finish_text(self);
        }
        // Choosing another tool applies a waiting gradient.
        if self.tools.current != Tool::Gradient {
            tools::gradient::commit(self);
        }
        tools::editor(self, &ctx);
        if screen.panels() {
            panels::dock::floating(self, &ctx);
        }
        panels::dock::finish_drag(self, &ctx);
        tools::brush_picker::show(self, &ctx);
        self.update_toast(&ctx);
        dialogs::show(self, &ctx);
        crate::color_picker::show(self, &ctx);
        windows::show_all(self, &ctx);
        progress::show(self, &ctx);
        self.keep_history_log();
        self.mind_memory(&ctx);
        self.release_tab_focus(&ctx);
        self.tools.elsewhere =
            ctx.egui_wants_keyboard_input() || crate::color_picker::is_open(&ctx);
    }
}
