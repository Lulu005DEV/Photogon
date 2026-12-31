//! The small message about a new version, in the lower right corner of the
//! canvas, where it waits and is in nobody's way.

use egui::{Align2, Area, Context, Frame, Id, Order, ProgressBar, Ui, vec2};

use super::release::{PAGE, Release, Version};
use super::{Step, Updates};
use crate::app::PhotogonApp;
use crate::models::fetching::megabytes;

enum Choice {
    Update,
    Page,
    Later,
    Skip,
    Stop,
    Restart,
}

fn found(ui: &mut Ui, r: &Release) -> Option<Choice> {
    ui.strong(format!("Photogon {} is out", r.version));
    ui.weak(match &r.package {
        Some(p) => format!(
            "You have {}. The download is {}.",
            Version::own(),
            megabytes(p.size)
        ),
        None => format!("You have {}. It is on Photogon's page.", Version::own()),
    });
    ui.add_space(4.0);
    let mut choice = None;
    ui.horizontal(|ui| {
        let (name, does) = match r.package {
            Some(_) => ("Update", Choice::Update),
            None => ("Open Download Page", Choice::Page),
        };
        if ui.button(name).clicked() {
            choice = Some(does);
        }
        if ui.button("Later").clicked() {
            choice = Some(Choice::Later);
        }
        if ui.button("Skip This Version").clicked() {
            choice = Some(Choice::Skip);
        }
    });
    if r.package.is_some() {
        ui.hyperlink_to("What is new", PAGE);
    }
    choice
}

fn content(ui: &mut Ui, updates: &Updates) -> Option<Choice> {
    match &updates.step {
        Step::Found(r) => found(ui, r),
        Step::Coming {
            release, progress, ..
        } => {
            ui.strong(format!("Downloading Photogon {}", release.version));
            let all = release.package.as_ref().map_or(1, |p| p.size.max(1));
            let share = (progress.done() as f64 / all as f64).min(1.0) as f32;
            let bar = ProgressBar::new(share).desired_width(240.0);
            ui.add(bar.show_percentage());
            ui.button("Cancel").clicked().then_some(Choice::Stop)
        }
        Step::Ready { release, .. } => {
            ui.strong(format!("Photogon {} is ready", release.version));
            ui.weak("Photogon closes, asks about unsaved work, and starts again.");
            ui.add_space(4.0);
            let mut choice = None;
            ui.horizontal(|ui| {
                if ui.button("Restart Now").clicked() {
                    choice = Some(Choice::Restart);
                }
                if ui.button("Later").clicked() {
                    choice = Some(Choice::Later);
                }
            });
            choice
        }
        Step::Nothing | Step::Looking { .. } => None,
    }
}

impl PhotogonApp {
    pub(crate) fn update_toast(&mut self, ctx: &Context) {
        let quiet = matches!(self.updates.step, Step::Nothing | Step::Looking { .. });
        // One thing at a time: not over a window that wants an answer.
        if quiet || self.updates.hidden || self.dialog.is_some() || self.quitting {
            return;
        }
        let corner = self.workspace.geometry.canvas.right_bottom() - vec2(16.0, 16.0);
        let area = Area::new(Id::unique("new version"))
            .order(Order::Foreground)
            .pivot(Align2::RIGHT_BOTTOM)
            .fixed_pos(corner);
        let updates = &self.updates;
        let choice = area.show(ctx, |ui| {
            let frame = Frame::popup(ui.style());
            frame.show(ui, |ui| content(ui, updates)).inner
        });
        match choice.inner {
            None => {}
            Some(Choice::Update) => self.fetch_update(ctx),
            Some(Choice::Page) => {
                ctx.open_url(egui::OpenUrl::new_tab(PAGE));
                self.updates.hidden = true;
            }
            Some(Choice::Later) => self.updates.hidden = true,
            Some(Choice::Skip) => {
                if let Step::Found(r) = &self.updates.step {
                    self.settings.updates.skipped = r.version.to_string();
                }
                self.updates.step = Step::Nothing;
            }
            Some(Choice::Stop) => {
                if let Step::Coming { progress, .. } = &self.updates.step {
                    progress.stop();
                }
            }
            Some(Choice::Restart) => self.restart_for_update(ctx),
        }
    }
}
