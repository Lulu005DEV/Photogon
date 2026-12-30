//! The box that comes up when something takes a while: what it is, how far it
//! is, and a way out. Also what was asked for in the meantime.

use egui::{Align2, Area, Context, Frame, Key, Order, ProgressBar, vec2};

use crate::app::PhotogonApp;
use crate::commands::Command;

/// Shorter waits pass without it, in seconds.
const AFTER: f32 = 0.7;
/// The most commands that are kept until the work is done.
const MOST: usize = 4;

impl PhotogonApp {
    /// Remembers a command that came while something was being worked out, or
    /// several that share a key: the first that can run then is meant.
    pub fn keep_for_later(&mut self, commands: Vec<Command>) {
        if self.jobs.is_busy() && self.later.len() < MOST && !commands.is_empty() {
            let tab = self.tab().map(|t| t.id);
            self.later.push((tab, commands));
        }
    }

    /// Runs what was asked for while there was no time for it.
    pub(crate) fn run_later(&mut self, ctx: &Context) {
        if self.jobs.is_busy() || self.later.is_empty() {
            return;
        }
        let (tab, commands) = self.later.remove(0);
        let command = commands.into_iter().find(|c| c.enabled(self));
        if let Some(command) = command.filter(|_| self.tab().map(|t| t.id) == tab) {
            self.run(ctx, command);
        }
        ctx.request_repaint();
    }

    /// Gives up what is being worked out.
    pub fn cancel_work(&mut self) {
        self.later.clear();
        if let Some(label) = self.jobs.cancel() {
            self.status = format!("{label} was cancelled.");
        } else if self.preview.as_ref().is_some_and(|p| p.is_waited_for()) {
            self.cancel_preview();
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context) {
    let held = app.jobs.held().or_else(|| app.preview.as_ref()?.held());
    let Some(held) = held else {
        return;
    };
    if held.seconds < AFTER {
        let left = std::time::Duration::from_secs_f32(AFTER - held.seconds + 0.01);
        return ctx.request_repaint_after(left);
    }
    let mut stop = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
    Area::new(egui::Id::unique("progress"))
        .order(Order::Tooltip)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            Frame::window(ui.style()).show(ui, |ui| {
                ui.set_width(320.0);
                ui.label(&held.label);
                ui.horizontal(|ui| {
                    let bar = ProgressBar::new(held.done.unwrap_or(1.0))
                        .desired_width(220.0)
                        .desired_height(8.0);
                    match held.done {
                        Some(_) => {
                            ui.add(bar);
                        }
                        // Nobody knows how long: it moves, and time is told.
                        None => waves(ui),
                    }
                    ui.weak(format!("{:.0} s", held.seconds));
                });
                ui.horizontal(|ui| {
                    ui.add_space(250.0);
                    stop |= ui.button("Cancel").clicked();
                });
            });
        });
    ctx.request_repaint_after(std::time::Duration::from_millis(100));
    if stop {
        app.cancel_work();
    }
}

/// A piece of bar that runs from end to end.
fn waves(ui: &mut egui::Ui) {
    let (rect, response) = ui.allocate_exact_size(vec2(220.0, 8.0), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::new(egui::Role::ProgressIndicator));
    let round = rect.height() / 2.0;
    let track = ui.visuals().extreme_bg_color;
    ui.painter().rect_filled(rect, round, track);
    let at = (ui.input(|i| i.time) * 0.6).fract() as f32;
    let long = rect.width() * 0.3;
    let left = rect.left() + (rect.width() + long) * at - long;
    let piece = egui::Rect::from_min_size(egui::pos2(left, rect.top()), vec2(long, rect.height()));
    let color = ui.visuals().selection.bg_fill;
    ui.painter()
        .rect_filled(piece.intersect(rect), round, color);
}
