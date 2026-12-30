//! The three stages of the window: choosing, running, and the report.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{TryRecvError, channel};

use egui::{Context, ProgressBar, ScrollArea, TextEdit};
use photogon_core::automate::run_batch;

use super::{BatchDialog, Msg, Running, Stage, form};
use crate::app::PhotogonApp;
use crate::automate::droplet;
use crate::dialogs::{Outcome, last_line, modal};

pub(super) fn form(app: &mut PhotogonApp, ctx: &Context, d: &mut BatchDialog) -> Outcome {
    let (mut run, mut droplet, mut cancel) = (false, false, false);
    let ready = !d.files().is_empty();
    let closed = modal(ctx, 460.0, |ui| {
        ui.heading(d.title());
        ui.add_space(6.0);
        form::form(app, ui, d);
        if !d.note.is_empty() {
            ui.colored_label(ui.visuals().warn_fg_color, d.note.clone());
        }
        last_line(ui, |ui| {
            cancel = ui.button("Cancel").clicked();
            run = ui.add_enabled(ready, egui::Button::new("Run")).clicked();
            let tip = "Makes a file that runs this job on pictures dropped onto it. \
                       Untested on a real Windows desktop.";
            droplet = ui
                .button("Create Droplet (untested)…")
                .on_hover_text(tip)
                .clicked();
        });
    });
    if droplet {
        make_droplet(app, d);
    }
    if run {
        start(app, ctx, d);
    }
    if cancel || closed {
        return Outcome::Close;
    }
    Outcome::Keep
}

fn start(app: &mut PhotogonApp, ctx: &Context, d: &mut BatchDialog) {
    let job = match d.job(&app.settings.actions) {
        Ok(job) => job,
        Err(why) => {
            d.note = why;
            return;
        }
    };
    d.note.clear();
    let files = d.files().to_vec();
    let (sender, incoming) = channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    let fonts = app.fonts.clone();
    let ctx = ctx.clone();
    let total = files.len();
    std::thread::spawn(move || {
        let shared = fonts.shared();
        let mut progress = |done: usize, total: usize, path: &std::path::Path| {
            let name = crate::files::file_name(path);
            let _ = sender.send(Msg::Progress(done, total, name));
            ctx.request_repaint();
        };
        let report = run_batch(&job, &files, &shared, &flag, &mut progress);
        let _ = sender.send(Msg::Done(report));
        ctx.request_repaint();
    });
    d.stage = Stage::Running(Running {
        incoming,
        cancel,
        done: 0,
        total,
        name: String::new(),
    });
}

pub(super) fn running(ctx: &Context, d: &mut BatchDialog) -> Outcome {
    let title = d.title();
    let Stage::Running(run) = &mut d.stage else {
        return Outcome::Keep;
    };
    let mut finished = None;
    loop {
        match run.incoming.try_recv() {
            Ok(Msg::Progress(done, total, name)) => {
                (run.done, run.total, run.name) = (done, total, name)
            }
            Ok(Msg::Done(report)) => finished = Some(report),
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => {
                if finished.is_none() {
                    finished = Some(photogon_core::automate::Report {
                        stopped: true,
                        ..Default::default()
                    });
                }
                break;
            }
        }
    }
    if let Some(report) = finished {
        d.stage = Stage::Done(report);
        return Outcome::Keep;
    }
    let mut stop = false;
    let closed = modal(ctx, 460.0, |ui| {
        ui.heading(title);
        let fraction = run.done as f32 / run.total.max(1) as f32;
        ui.add(ProgressBar::new(fraction).text(format!("{} of {}", run.done, run.total)));
        ui.label(&run.name);
        stop = ui
            .button("Stop")
            .on_hover_text("Finish the picture being worked on, then stop")
            .clicked();
    });
    if stop || closed {
        run.cancel.store(true, Ordering::Relaxed);
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(100));
    Outcome::Keep
}

pub(super) fn finished(app: &mut PhotogonApp, ctx: &Context, d: &mut BatchDialog) -> Outcome {
    let title = d.title();
    let Stage::Done(report) = &d.stage else {
        return Outcome::Keep;
    };
    let (mut close, mut save) = (false, false);
    let mut text = report.to_text();
    let closed = modal(ctx, 520.0, |ui| {
        ui.heading(format!("{title}: finished"));
        ui.label(report.summary());
        ScrollArea::vertical()
            .max_height(260.0)
            .min_scrolled_height(260.0)
            .show(ui, |ui| {
                let edit = TextEdit::multiline(&mut text).font(egui::TextStyle::Monospace);
                ui.add(edit.desired_width(f32::INFINITY).interactive(false));
            });
        ui.horizontal(|ui| {
            close = ui.button("Close").clicked();
            save = ui.button("Save Report…").clicked();
        });
    });
    if save {
        let full = report.to_text();
        if let Some(path) = app.picker.save(None, "Report.txt", &[("Text", &["txt"])]) {
            app.status = match std::fs::write(&path, full) {
                Ok(()) => "Report saved.".to_owned(),
                Err(e) => format!("Could not save the report: {e}."),
            };
        }
    }
    if close || closed {
        Outcome::Close
    } else {
        Outcome::Keep
    }
}

fn make_droplet(app: &mut PhotogonApp, d: &mut BatchDialog) {
    let job = match d.job(&app.settings.actions) {
        Ok(job) => job,
        Err(why) => {
            d.note = why;
            return;
        }
    };
    let filters: &[crate::files::Filter] = &[("Droplet", &[droplet::EXTENSION])];
    let name = format!("Photogon Droplet.{}", droplet::EXTENSION);
    let Some(path) = app.picker.save(None, &name, filters) else {
        return;
    };
    // Inside an AppImage the program is in a folder that is gone afterwards.
    let image = std::env::var_os("APPIMAGE").map(std::path::PathBuf::from);
    let exe = image.unwrap_or_else(|| std::env::current_exe().unwrap_or_default());
    match droplet::create(&job, &path, &exe) {
        Ok(made) => {
            d.note.clear();
            let how = if cfg!(windows) {
                "Drop pictures or folders on it. Untested on a real Windows desktop."
            } else {
                "Run it with pictures or folders after its name (files cannot be dropped on a \
                 script). Untested on a Mac."
            };
            app.status = format!("Droplet written to {}. {how}", made.launcher.display());
        }
        Err(why) => d.note = why,
    }
}
