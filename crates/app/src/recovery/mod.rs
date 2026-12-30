//! Autosave and crash recovery.
//!
//! Every few minutes each modified document is written to the recovery folder
//! as a project file. Saving or closing a document deletes its copy, so what is
//! left after a crash is exactly the work that was never saved.

mod files;

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use egui::Context;
use photogon_core::{Document, io};

pub use files::{Recovered, remove, scan};

use crate::app::PhotogonApp;
use crate::dialogs::Dialog;

/// A name for this run, so its recovery files cannot clash with another's.
pub fn new_session() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("s{}-{nanos}", std::process::id())
}

/// Writes the recovery copy of one document.
fn write_copy(dir: &Path, file: &Path, doc: &Document, name: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    io::save(doc, file).map_err(|e| e.to_string())?;
    files::write_note(file, name).map_err(|e| e.to_string())
}

impl PhotogonApp {
    /// Called every frame: autosaves when due and keeps the settings file current.
    pub fn tick(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        let minutes = f64::from(self.settings.autosave_minutes);
        if minutes > 0.0 && now - self.last_autosave >= minutes * 60.0 {
            self.last_autosave = now;
            self.autosave_now(ctx);
        }
        if now - self.last_sync >= 1.0 {
            self.last_sync = now;
            self.sync_settings();
        }
        ctx.request_repaint_after(Duration::from_secs(30));
    }

    /// Writes a recovery copy of every document changed since its last one.
    pub fn autosave_now(&mut self, ctx: &Context) {
        let Some(config) = self.config.clone() else {
            return;
        };
        let dir = config.recovery_dir();
        for tab in &mut self.tabs {
            let state = tab.history.state();
            if !tab.modified() {
                // Undone back to the saved state: nothing left to recover.
                if tab.autosaved.take().is_some() {
                    remove(&files::file_for(&dir, &self.session, tab.id));
                }
                continue;
            }
            if tab.autosaved == Some(state) {
                continue;
            }
            let (id, name, doc) = (tab.id, tab.name.clone(), tab.whole());
            let file = files::file_for(&dir, &self.session, id);
            let label = format!("Autosaving {name}");
            let dir = dir.clone();
            self.jobs.spawn(ctx, label, move || {
                let result = write_copy(&dir, &file, &doc, &name);
                Box::new(move |app: &mut PhotogonApp| match result {
                    Ok(()) => {
                        if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == id) {
                            tab.autosaved = Some(state);
                        }
                    }
                    Err(e) => app.status = format!("Autosave failed: {e}"),
                })
            });
        }
    }

    /// Writes what is still unsaved at the very end, without going to the
    /// background: there is no later.
    pub(crate) fn keep_unsaved(&mut self) {
        let Some(config) = &self.config else {
            return;
        };
        let dir = config.recovery_dir();
        for tab in &self.tabs {
            let newest = tab.autosaved == Some(tab.history.state());
            if !tab.modified() || newest {
                continue;
            }
            let file = files::file_for(&dir, &self.session, tab.id);
            if let Err(e) = write_copy(&dir, &file, &tab.whole(), &tab.name) {
                log::error!("\"{}\" could not be kept: {e}", tab.name);
            }
        }
    }

    /// Deletes this session's recovery copy of a tab, once its work is safe.
    pub fn forget_recovery(&self, tab: u64) {
        if let Some(config) = &self.config {
            remove(&files::file_for(&config.recovery_dir(), &self.session, tab));
        }
    }

    /// Looks for documents a crashed session left behind and offers them.
    pub fn offer_recovery(&mut self) {
        let Some(config) = &self.config else {
            return;
        };
        let found = scan(&config.recovery_dir());
        if !found.is_empty() {
            self.dialog = Some(Dialog::Recover(found));
        }
    }

    /// Opens a recovered document as an unsaved tab, then deletes its file.
    pub fn restore(&mut self, ctx: &Context, recovered: Recovered) {
        let label = format!("Recovering {}", recovered.name);
        self.jobs.spawn(ctx, label, move || {
            let result = io::open(&recovered.file);
            Box::new(move |app: &mut PhotogonApp| match result {
                Ok(loaded) => {
                    let name = format!("{} (recovered)", recovered.name);
                    app.add_tab(loaded.doc, name, None);
                    if let Some(tab) = app.tab_mut() {
                        tab.mark_unsaved();
                    }
                    remove(&recovered.file);
                }
                Err(e) => app.warn("Could not recover the document", vec![e.to_string()]),
            })
        });
    }
}
