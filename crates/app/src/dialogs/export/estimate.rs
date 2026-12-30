//! The file size an export is expected to have, worked out by encoding it
//! in the background while the window stays usable.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use egui::Context;
use photogon_core::Document;
use photogon_core::io::{ExportFormat, Options, encoded_size};

/// What the numbers were worked out for.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    format: ExportFormat,
    files: Vec<Options>,
}

type Answer = Result<usize, String>;

pub struct Estimate {
    key: Option<Key>,
    answers: Vec<Option<Answer>>,
    incoming: Option<Receiver<(usize, Answer)>>,
    /// When to start, so that dragging a slider does not start a job at
    /// every frame.
    start_at: Option<f64>,
    /// Seconds to wait after the last change. Tests set this to nothing.
    pub delay: f64,
}

impl Default for Estimate {
    fn default() -> Self {
        Self {
            key: None,
            answers: Vec::new(),
            incoming: None,
            start_at: None,
            delay: 0.4,
        }
    }
}

/// A file size in words.
pub fn human(bytes: usize) -> String {
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} bytes")
    } else if b < 1024.0 * 1024.0 {
        format!("{:.0} KB", b / 1024.0)
    } else {
        format!("{:.1} MB", b / (1024.0 * 1024.0))
    }
}

impl Estimate {
    /// Call every frame, with the options of every file to be written. Starts a job when the settings have stopped changing
    /// and collects whatever the running job has finished.
    pub fn update(
        &mut self,
        ctx: &Context,
        doc: &Document,
        format: ExportFormat,
        files: &[Options],
    ) {
        let now = ctx.input(|i| i.time);
        let key = Key {
            format,
            files: files.to_vec(),
        };
        if self.key.as_ref() != Some(&key) {
            self.key = Some(key);
            self.answers = vec![None; files.len()];
            // A job still running for the old settings is left to finish; its
            // results have nowhere to go.
            self.incoming = None;
            self.start_at = Some(now + self.delay);
        }
        if let Some(at) = self.start_at {
            if now >= at {
                self.start_at = None;
                self.start(ctx, doc.clone());
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(at - now));
            }
        }
        self.collect(ctx);
    }

    fn start(&mut self, ctx: &Context, doc: Document) {
        let Some(key) = self.key.clone() else {
            return;
        };
        let (send, receive) = channel();
        let repaint = ctx.clone();
        let job = move || {
            for (n, options) in key.files.iter().enumerate() {
                let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    encoded_size(&doc, key.format, *options).map_err(|e| e.to_string())
                }))
                .unwrap_or_else(|_| Err("the size could not be worked out".into()));
                if send.send((n, answer)).is_err() {
                    return;
                }
                repaint.request_repaint();
            }
        };
        if std::thread::Builder::new()
            .name("export-size".into())
            .spawn(job)
            .is_ok()
        {
            self.incoming = Some(receive);
        } else {
            self.answers =
                vec![Some(Err("the size could not be worked out".into())); self.answers.len()];
        }
    }

    fn collect(&mut self, ctx: &Context) {
        let Some(receive) = &self.incoming else {
            return;
        };
        loop {
            match receive.try_recv() {
                Ok((n, answer)) => {
                    if let Some(slot) = self.answers.get_mut(n) {
                        *slot = Some(answer);
                    }
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return;
                }
                Err(TryRecvError::Disconnected) => break,
            }
        }
        self.incoming = None;
    }

    /// The words for row `n`.
    pub fn text(&self, n: usize) -> String {
        match self.answers.get(n) {
            Some(Some(Ok(bytes))) => format!("About {}.", human(*bytes)),
            Some(Some(Err(why))) => format!("No size: {why}"),
            _ => "Working out the file size…".into(),
        }
    }

    /// True while the numbers are still being worked out.
    pub fn busy(&self) -> bool {
        self.start_at.is_some() || self.incoming.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::human;

    #[test]
    fn sizes_are_said_in_the_nearest_unit() {
        assert_eq!(human(12), "12 bytes");
        assert_eq!(human(2048), "2 KB");
        assert_eq!(human(5 * 1024 * 1024 + 512 * 1024), "5.5 MB");
    }
}
