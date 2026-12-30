//! Batch and Image Processor: run an action and write files for every picture
//! in a folder, in the background, with a report at the end. The work is
//! `photogon_core::automate`; this is the window.

mod build;
mod form;
mod stage;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;

use egui::Context;
use photogon_core::automate::{Clash, Report};

pub use build::{Kind, Out};

use super::Outcome;
use crate::app::PhotogonApp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// One kind of file for each picture.
    Batch,
    /// Several kinds at once, each in a folder of its own.
    Processor,
}

pub(super) enum Msg {
    Progress(usize, usize, String),
    Done(Report),
}

pub(super) struct Running {
    pub incoming: Receiver<Msg>,
    pub cancel: Arc<AtomicBool>,
    pub done: usize,
    pub total: usize,
    pub name: String,
}

pub(super) enum Stage {
    Form,
    Running(Running),
    Done(Report),
}

pub struct BatchDialog {
    pub mode: Mode,
    pub sources: Vec<PathBuf>,
    pub subfolders: bool,
    /// The action to run on every picture, by place in the actions list.
    pub action: Option<usize>,
    pub fit: bool,
    pub fit_width: u32,
    pub fit_height: u32,
    /// `None` writes next to each original.
    pub destination: Option<PathBuf>,
    pub clash: Clash,
    pub(super) single: Out,
    pub(super) rows: Vec<Out>,
    pub(super) stage: Stage,
    /// The pictures found in `sources`, worked out again when they change.
    pub(super) files: Vec<PathBuf>,
    stale: bool,
    pub note: String,
}

impl BatchDialog {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            sources: Vec::new(),
            subfolders: true,
            action: None,
            fit: mode == Mode::Processor,
            fit_width: 1920,
            fit_height: 1080,
            destination: None,
            clash: Clash::Number,
            single: Out::new(Kind::Image(crate::settings::ExportKind::Png)),
            rows: build::processor_rows(),
            stage: Stage::Form,
            files: Vec::new(),
            stale: false,
            note: String::new(),
        }
    }

    /// The pictures to work on, as found now.
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    pub(super) fn sources_changed(&mut self) {
        self.stale = true;
    }

    pub fn title(&self) -> &'static str {
        match self.mode {
            Mode::Batch => "Batch",
            Mode::Processor => "Image Processor",
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut BatchDialog) -> Outcome {
    if std::mem::take(&mut d.stale) {
        d.files = photogon_core::automate::collect(&d.sources, d.subfolders);
    }
    match d.stage {
        Stage::Form => stage::form(app, ctx, d),
        Stage::Running(_) => stage::running(ctx, d),
        Stage::Done(_) => stage::finished(app, ctx, d),
    }
}
