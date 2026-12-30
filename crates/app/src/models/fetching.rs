//! A download that is going on.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use egui::Context;
use photogon_ai::fetch::{self, Failed, Progress};
use photogon_ai::{Error, Model};

use crate::app::PhotogonApp;
use crate::dialogs::Dialog;

pub struct Fetching {
    pub model: Model,
    pub progress: Arc<Progress>,
    end: Receiver<Result<(), Failed>>,
}

impl Fetching {
    /// How much is here, from 0 to 1.
    pub fn share(&self) -> f32 {
        (self.progress.done() as f64 / self.model.size() as f64).min(1.0) as f32
    }
}

/// "96 MB".
pub fn megabytes(bytes: u64) -> String {
    format!("{} MB", (bytes as f64 / 1e6).round())
}

impl PhotogonApp {
    pub(crate) fn fetch_model(&mut self, ctx: &Context, model: Model) {
        let Some(store) = self.models.store().cloned() else {
            return;
        };
        let progress = Arc::new(Progress::default());
        let (sender, end) = channel();
        let (seen, ctx) = (progress.clone(), ctx.clone());
        std::thread::spawn(move || {
            // The program may have been closed; then nobody listens.
            let _ = sender.send(fetch::model(&store, model, &seen));
            ctx.request_repaint();
        });
        self.models.fetching = Some(Fetching {
            model,
            progress,
            end,
        });
    }

    /// Takes the end of a download.
    pub(crate) fn poll_fetching(&mut self, ctx: &Context) {
        let Some(fetching) = &self.models.fetching else {
            return;
        };
        let Ok(end) = fetching.end.try_recv() else {
            let share = (fetching.share() * 100.0).floor();
            let name = fetching.model.about().name;
            if !matches!(self.dialog, Some(Dialog::Model(_))) {
                self.status = format!("Downloading {name}: {share}%");
            }
            ctx.request_repaint_after(Duration::from_millis(200));
            return;
        };
        let model = fetching.model;
        self.models.fetching = None;
        self.models.look();
        let name = model.about().name;
        let words = match &end {
            Ok(()) => format!("{name} is ready."),
            Err(e) => format!("{name} was not downloaded: {e}."),
        };
        if let Some(Dialog::Model(offer)) = &mut self.dialog
            && offer.model == model
        {
            offer.ended(end);
            return;
        }
        if matches!(end, Err(Failed::Stopped)) {
            self.status = String::new();
        } else {
            self.notice(words);
        }
    }

    /// Takes a model from a file the person downloaded by hand.
    pub(crate) fn adopt_model(&mut self, parent: Option<&eframe::Frame>) {
        let kinds = [("Model files", &["onnx", "pt"][..]), ("All files", &["*"])];
        let Some(path) = self.picker.open_kind(parent, &kinds) else {
            return;
        };
        let Some(store) = self.models.store().cloned() else {
            return;
        };
        let words = match store.adopt(&path) {
            Ok(model) => {
                self.models.look();
                let name = model.about().name;
                if self.models.is_here(model) {
                    format!("{name} is ready.")
                } else {
                    format!("{name} needs one more file.")
                }
            }
            Err(Error::Damaged) => "That is not one of the files Photogon can use.".to_owned(),
            Err(e) => format!("The file could not be copied: {e}."),
        };
        self.notice(words);
    }
}
