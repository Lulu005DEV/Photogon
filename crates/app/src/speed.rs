//! `photogon --speed-test PICTURE…` measures what is waited for: starting,
//! opening, moving about, a slider and a blur. It prints the numbers and
//! closes. No other run is touched by it.

use std::time::{Duration, Instant};

use egui::{Context, ViewportCommand, vec2};
use photogon_core::adjust::Adjustment;
use photogon_core::doc::LayerKind;
use photogon_core::filter::{Filter, apply_to_layer};

use crate::app::PhotogonApp;
use crate::commands::Command;

/// Frames measured for each way of moving.
const FRAMES: usize = 180;
const SLIDES: usize = 40;

enum Stage {
    Starting,
    /// Waiting for a file to be in a tab, and then for it to be drawn.
    Opening(Instant, Option<f32>),
    Pan(usize),
    Zoom(usize),
    /// How far the slider has moved, and since when that is waited for.
    Slider(usize, Instant, u64),
    /// Waiting for what was shown quickly to be drawn properly.
    Refining(Instant),
    Blur(Instant),
    /// The time is taken; what is drawn after it is not counted.
    Settling,
    Done,
}

pub struct SpeedTest {
    app: PhotogonApp,
    began: Instant,
    files: Vec<std::path::PathBuf>,
    stage: Stage,
    /// Milliseconds of the stage that is running.
    taken: Vec<f32>,
}

impl SpeedTest {
    pub fn new(app: PhotogonApp, files: Vec<std::path::PathBuf>, began: Instant) -> Self {
        Self {
            app,
            began,
            files,
            stage: Stage::Starting,
            taken: Vec::new(),
        }
    }

    /// Prints the middle, the 95th of a hundred and the worst.
    fn tell(&mut self, what: &str) {
        self.taken.sort_by(f32::total_cmp);
        let at = |share: f32| {
            let last = self.taken.len().saturating_sub(1) as f32;
            let i = (last * share).round() as usize;
            self.taken.get(i).copied().unwrap_or(0.0)
        };
        println!(
            "{what}: {:.1} ms in the middle, {:.1} ms at 95%, {:.1} ms at worst",
            at(0.5),
            at(0.95),
            at(1.0)
        );
        self.taken.clear();
    }

    /// Everything in view is there, if perhaps only quickly drawn.
    fn drawn(&self) -> bool {
        let there = |t: &crate::session::Tab| t.cache.arrived() > 0 && !t.cache.is_behind();
        self.app.tab().is_some_and(there)
    }

    fn arrived(&self) -> u64 {
        let of = |t: &crate::session::Tab| t.cache.arrived();
        self.app.tab().filter(|_| self.drawn()).map_or(0, of)
    }

    fn next_file(&mut self, ctx: &Context) -> Stage {
        while !self.app.tabs.is_empty() {
            self.app.close_tab(0);
        }
        if self.files.is_empty() {
            return Stage::Done;
        }
        let file = self.files.remove(0);
        println!("\n{}", file.display());
        self.app.open_path(ctx, file);
        Stage::Opening(Instant::now(), None)
    }

    fn step(&mut self, ctx: &Context, frame_ms: f32) {
        let stage = std::mem::replace(&mut self.stage, Stage::Done);
        self.stage = match stage {
            Stage::Starting => {
                println!("Started after {:.2} s", self.began.elapsed().as_secs_f32());
                self.next_file(ctx)
            }
            Stage::Opening(since, None) if self.app.tab().is_some() => {
                Stage::Opening(since, Some(since.elapsed().as_secs_f32()))
            }
            Stage::Opening(since, Some(open)) if self.drawn() => {
                self.about(open, since.elapsed().as_secs_f32());
                Stage::Pan(0)
            }
            Stage::Pan(FRAMES) => {
                self.tell("A frame while the picture is moved");
                Stage::Zoom(0)
            }
            Stage::Pan(n) => {
                self.move_about(n, false);
                self.taken.push(frame_ms);
                Stage::Pan(n + 1)
            }
            Stage::Zoom(FRAMES) => {
                self.tell("A frame while zooming");
                self.app.new_adjustment_layer(Command::BrightnessContrast);
                Stage::Slider(0, Instant::now(), 0)
            }
            Stage::Zoom(n) => {
                self.move_about(n, true);
                self.taken.push(frame_ms);
                Stage::Zoom(n + 1)
            }
            Stage::Slider(n, since, before) if self.arrived() > before => self.slide(n, since),
            Stage::Refining(since) if self.fine() => {
                let s = since.elapsed().as_secs_f32();
                println!("Drawn properly {s:.2} s after the last move");
                self.blur(ctx)
            }
            Stage::Blur(since) if !self.app.jobs.is_busy() => {
                println!(
                    "Gaussian Blur 50 px: {:.2} s",
                    since.elapsed().as_secs_f32()
                );
                Stage::Settling
            }
            Stage::Settling if self.fine() => self.next_file(ctx),
            Stage::Done => {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                Stage::Done
            }
            waiting => waiting,
        };
    }

    fn about(&self, open: f32, drawn: f32) {
        if let Some(doc) = self.app.tab().map(|t| &t.doc) {
            println!(
                "Opened {} × {}, {} layers: {open:.2} s, on the screen after {drawn:.2} s",
                doc.width,
                doc.height,
                doc.layer_count()
            );
        }
    }

    /// Round in circles, or in and out.
    fn move_about(&mut self, n: usize, zoom: bool) {
        let turn = n as f32 / FRAMES as f32 * std::f32::consts::TAU;
        let Some(tab) = self.app.tab_mut() else {
            return;
        };
        let middle = tab.view.area.center();
        if zoom {
            let to = tab.view.zoom * (1.0 + 0.04 * turn.sin());
            tab.view.zoom_at(middle, to);
        } else {
            if n == 0 {
                tab.view.actual_size();
            }
            tab.view.pan(vec2(turn.cos(), turn.sin()) * 25.0);
        }
    }

    fn fine(&self) -> bool {
        let rough = self.app.tab().is_some_and(|t| t.cache.is_rough());
        self.drawn() && !rough && !self.app.is_busy()
    }

    fn blur(&mut self, ctx: &Context) -> Stage {
        self.app.edit_job(ctx, "Gaussian Blur", |doc| {
            let bottom = doc.root().first().copied();
            let blur = Filter::GaussianBlur { radius: 50.0 };
            bottom.is_some_and(|id| apply_to_layer(doc, id, blur))
        });
        Stage::Blur(Instant::now())
    }

    fn slide(&mut self, n: usize, since: Instant) -> Stage {
        // The first one is the layer itself coming.
        if n > 0 {
            self.taken.push(since.elapsed().as_secs_f32() * 1000.0);
        }
        if n == SLIDES {
            self.tell("From a slider's move to the picture");
            return Stage::Refining(since);
        }
        if let Some(tab) = self.app.tab_mut() {
            tab.view.fit_pending |= n == 0;
            if let Some(layer) = tab.doc.active_layer_mut()
                && let LayerKind::Adjustment(a) = &mut layer.props.kind
                && let Adjustment::BrightnessContrast { brightness, .. } = a.as_mut()
            {
                *brightness = n as i32 * 2 - 40;
            }
        }
        Stage::Slider(n + 1, Instant::now(), self.arrived())
    }
}

impl eframe::App for SpeedTest {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // What the frame before this one took, without waiting for the screen.
        let last = frame.info().cpu_usage.unwrap_or(0.0) * 1000.0;
        self.app.ui(ui, frame);
        let ctx = ui.ctx().clone();
        self.step(&ctx, last);
        // Work in the background asks for a frame by itself. Drawing all the
        // time would take time from it where the processor draws the screen.
        match self.stage {
            Stage::Pan(_) | Stage::Zoom(_) => ctx.request_repaint(),
            _ => ctx.request_repaint_after(Duration::from_millis(100)),
        }
    }
}
