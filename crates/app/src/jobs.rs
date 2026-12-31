//! Slow work runs on its own thread and hands back a closure for the UI thread.

use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use egui::Context;
use photogon_core::filter::{Watch, watched};

use crate::app::PhotogonApp;
use crate::dialogs::Dialog;

/// Applies a finished job's result to the application.
pub type Finish = Box<dyn FnOnce(&mut PhotogonApp) + Send>;

struct Running {
    id: u64,
    label: String,
    since: Instant,
    /// Set for work that can be given up: its result is all it leaves.
    watch: Option<Watch>,
}

/// What is said about work that takes a while.
pub struct Held {
    pub label: String,
    pub seconds: f32,
    /// How much is done, 0 to 1, if that is known.
    pub done: Option<f32>,
}

pub struct Jobs {
    sender: Sender<(u64, Option<Finish>)>,
    receiver: Receiver<(u64, Option<Finish>)>,
    running: Vec<Running>,
    next: u64,
}

impl Default for Jobs {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self {
            sender,
            receiver,
            running: Vec::new(),
            next: 0,
        }
    }
}

impl Jobs {
    pub fn spawn(
        &mut self,
        ctx: &Context,
        label: impl Into<String>,
        work: impl FnOnce() -> Finish + Send + 'static,
    ) {
        self.start(ctx, label.into(), None, work);
    }

    /// Like `spawn`, for work that may be given up: nobody waits for more
    /// than its result.
    pub fn spawn_held(
        &mut self,
        ctx: &Context,
        label: impl Into<String>,
        work: impl FnOnce() -> Finish + Send + 'static,
    ) {
        let watch = Watch::default();
        let held = watch.clone();
        self.start(ctx, label.into(), Some(watch), move || watched(held, work));
    }

    fn start(
        &mut self,
        ctx: &Context,
        label: String,
        watch: Option<Watch>,
        work: impl FnOnce() -> Finish + Send + 'static,
    ) {
        let id = self.next;
        self.next += 1;
        self.running.push(Running {
            id,
            label,
            since: Instant::now(),
            watch,
        });
        let sender = self.sender.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            // A panic inside a job is reported instead of leaving it "running".
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
            // The app may have closed; then there is nobody left to tell.
            let _ = sender.send((id, result.ok()));
            ctx.request_repaint();
        });
    }

    /// Label of the oldest job still running.
    pub fn current(&self) -> Option<&str> {
        self.running.first().map(|r| r.label.as_str())
    }

    pub fn is_busy(&self) -> bool {
        !self.running.is_empty()
    }

    /// The oldest job that can be given up.
    pub fn held(&self) -> Option<Held> {
        let held = |r: &Running| {
            Some(Held {
                label: r.label.clone(),
                seconds: r.since.elapsed().as_secs_f32(),
                done: r.watch.as_ref()?.done(),
            })
        };
        self.running.iter().find_map(held)
    }

    /// Gives up that job. It may go on for a moment, but nothing comes of it.
    pub fn cancel(&mut self) -> Option<String> {
        let at = self.running.iter().position(|r| r.watch.is_some())?;
        let job = self.running.remove(at);
        if let Some(w) = job.watch {
            w.stop.store(true, Ordering::Relaxed);
        }
        Some(job.label)
    }

    /// Finished jobs; `Err` holds the label of one that crashed.
    pub fn finished(&mut self) -> Vec<Result<Finish, String>> {
        let mut out = Vec::new();
        while let Ok((id, finish)) = self.receiver.try_recv() {
            // What was given up is not in the list any more.
            let Some(at) = self.running.iter().position(|r| r.id == id) else {
                continue;
            };
            let label = self.running.remove(at).label;
            out.push(finish.ok_or(label));
        }
        out
    }
}

impl PhotogonApp {
    /// Collects results from the background threads.
    pub fn poll(&mut self, ctx: &Context) {
        for finished in self.jobs.finished() {
            match finished {
                Ok(apply) => apply(self),
                Err(label) => {
                    self.dialog = Some(Dialog::message(
                        "Something went wrong",
                        vec![format!("{label} stopped unexpectedly.")],
                    ));
                }
            }
        }
        self.run_later(ctx);
        for done in self.renderer.finished() {
            self.take_tiles(ctx, done);
        }
        self.tend_models(ctx);
        self.tend_updates(ctx);
        self.conform_colours();
        self.tidy_windows();
        self.sync_caches();
    }
}
