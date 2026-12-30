//! One picture in the Camera Raw window: its settings with their own undo.

use std::path::PathBuf;
use std::sync::Arc;

use egui::TextureHandle;
use photogon_core::develop::{Develop, Repaired, Source};

pub struct Photo {
    pub name: String,
    pub path: Option<PathBuf>,
    /// Nothing while the file is being read; what went wrong when it cannot.
    pub source: Result<Option<Arc<Source>>, String>,
    pub notes: Vec<String>,
    /// How it is with nothing done to it.
    pub start: Develop,
    pub now: Develop,
    settled: Develop,
    past: Vec<Develop>,
    ahead: Vec<Develop>,
    pub kept: Repaired,
    pub thumb: Option<TextureHandle>,
    pub chosen: bool,
    pub snapshots: Vec<(String, Develop)>,
}

impl Photo {
    pub fn new(name: String, path: Option<PathBuf>, start: Develop, now: Develop) -> Self {
        Self {
            name,
            path,
            source: Ok(None),
            notes: Vec::new(),
            start,
            settled: now.clone(),
            now,
            past: Vec::new(),
            ahead: Vec::new(),
            kept: Repaired::default(),
            thumb: None,
            chosen: false,
            snapshots: Vec::new(),
        }
    }

    pub fn ready(&self) -> Option<&Arc<Source>> {
        self.source.as_ref().ok()?.as_ref()
    }

    /// Makes what was changed since the last time one step back.
    pub fn settle(&mut self) {
        if self.now != self.settled {
            self.past
                .push(std::mem::replace(&mut self.settled, self.now.clone()));
            self.ahead.clear();
        }
    }

    pub fn undo(&mut self) {
        self.settle();
        if let Some(d) = self.past.pop() {
            self.ahead.push(std::mem::replace(&mut self.now, d));
            self.settled = self.now.clone();
        }
    }

    pub fn redo(&mut self) {
        if let Some(d) = self.ahead.pop().filter(|_| self.now == self.settled) {
            self.past.push(std::mem::replace(&mut self.now, d));
            self.settled = self.now.clone();
        }
    }

    pub fn can(&self) -> (bool, bool) {
        let changed = self.now != self.settled;
        (changed || !self.past.is_empty(), !self.ahead.is_empty())
    }

    /// The settings as they are, for a file.
    pub fn touched(&self) -> bool {
        self.now != self.start
    }
}
