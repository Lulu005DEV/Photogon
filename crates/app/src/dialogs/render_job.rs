//! Encoding a file in the background for a dialog's preview, once its
//! settings have stopped changing.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use egui::Context;
use photogon_core::Document;
use photogon_core::io::{ExportFormat, Options, Rendered, rendered};

type Key = (ExportFormat, Options);

pub struct RenderJob {
    wanted: Option<Key>,
    incoming: Option<Receiver<Result<Rendered, String>>>,
    start_at: Option<f64>,
    /// The newest file there is, and how many there were before it.
    pub done: Option<Rendered>,
    pub number: u64,
    /// What went wrong the last time, if anything.
    pub trouble: Option<String>,
    /// Seconds to wait after the last change. Tests set this to nothing.
    pub delay: f64,
}

impl Default for RenderJob {
    fn default() -> Self {
        Self {
            wanted: None,
            incoming: None,
            start_at: None,
            done: None,
            number: 0,
            trouble: None,
            delay: 0.3,
        }
    }
}

impl RenderJob {
    /// Call every frame.
    pub fn update(
        &mut self,
        ctx: &Context,
        doc: &Document,
        format: ExportFormat,
        options: Options,
    ) {
        let now = ctx.input(|i| i.time);
        if self.wanted != Some((format, options)) {
            self.wanted = Some((format, options));
            self.incoming = None;
            self.start_at = Some(now + self.delay);
        }
        if let Some(at) = self.start_at {
            if now < at {
                ctx.request_repaint_after(Duration::from_secs_f64(at - now));
                return;
            }
            self.start_at = None;
            let (send, receive) = channel();
            let (doc, again) = (doc.clone(), ctx.clone());
            let job = move || {
                let run = std::panic::AssertUnwindSafe(|| rendered(&doc, format, options));
                let made = std::panic::catch_unwind(run)
                    .map_err(|_| "the file could not be made".to_owned())
                    .and_then(|r| r.map_err(|e| e.to_string()));
                // The dialog may be closed by now; then nobody listens.
                let _ = send.send(made);
                again.request_repaint();
            };
            let thread = std::thread::Builder::new().name("export-preview".into());
            match thread.spawn(job) {
                Ok(_) => self.incoming = Some(receive),
                Err(e) => self.trouble = Some(e.to_string()),
            }
        }
        self.collect(ctx);
    }

    fn collect(&mut self, ctx: &Context) {
        let Some(receive) = &self.incoming else {
            return;
        };
        match receive.try_recv() {
            Ok(Ok(done)) => {
                (self.done, self.trouble) = (Some(done), None);
                self.number += 1;
            }
            Ok(Err(why)) => self.trouble = Some(why),
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(60));
                return;
            }
            Err(TryRecvError::Disconnected) => {}
        }
        self.incoming = None;
    }

    pub fn busy(&self) -> bool {
        self.start_at.is_some() || self.incoming.is_some()
    }

    /// The picture for a `PicturePane`.
    pub fn picture(&self) -> Option<(&Rendered, u64)> {
        self.done.as_ref().map(|d| (d, self.number))
    }
}
