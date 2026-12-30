//! Opening files in the background.

use std::path::PathBuf;

use egui::Context;
use photogon_core::io::{self, ImportOptions, SaveKind};

use super::file_name;
use crate::app::PhotogonApp;
use crate::color_settings;
use crate::dialogs::{Dialog, ImportDialog};

/// A photo from a camera as it is, for the Camera Raw window.
fn is_raw(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|e| io::raw::is_raw(&e.to_string_lossy().to_lowercase()))
}

impl PhotogonApp {
    /// Opens a file. An SVG or a PDF first asks how (size, pages).
    pub fn open_path(&mut self, ctx: &Context, path: PathBuf) {
        self.open_paths(ctx, vec![path]);
    }

    /// Opens several files. Those that ask first are looked at in one job, so
    /// their questions come in the order the files were given, not in the
    /// order separate jobs happen to finish.
    pub fn open_paths(&mut self, ctx: &Context, paths: Vec<PathBuf>) {
        let (presets, paths): (Vec<_>, Vec<_>) = paths
            .into_iter()
            .partition(|p| super::presets::is_preset(p));
        for path in presets {
            self.take_presets(&path);
        }
        let (ask, open): (Vec<_>, Vec<_>) =
            paths.into_iter().partition(|p| io::asks_how_to_open(p));
        let (raws, open): (Vec<_>, Vec<_>) = open.into_iter().partition(|p| is_raw(p));
        crate::develop::begin_raws(self, raws);
        for path in open {
            self.open_with(ctx, path, ImportOptions::default());
        }
        let Some(first) = ask.first() else {
            return;
        };
        let label = match ask.len() {
            1 => format!("Reading {}", file_name(first)),
            n => format!("Reading {n} files"),
        };
        self.jobs.spawn(ctx, label, move || {
            let probes: Vec<_> = ask.into_iter().map(|p| (io::probe(&p), p)).collect();
            Box::new(move |app: &mut PhotogonApp| {
                for (probe, path) in probes {
                    match probe {
                        Ok(Some(probe)) => app.ask_how_to_open(ImportDialog::new(path, probe)),
                        Ok(None) => {}
                        Err(e) => {
                            app.settings.recent.retain(|p| p != &path);
                            app.warn("Could not open the file", vec![e.to_string()]);
                        }
                    }
                }
            })
        });
    }

    /// Shows the Open dialog for a file now, or when the dialog in front is done.
    fn ask_how_to_open(&mut self, dialog: ImportDialog) {
        if self.dialog.is_none() {
            self.dialog = Some(Dialog::Import(Box::new(dialog)));
        } else {
            self.import_queue.push(dialog);
        }
    }

    pub fn open_with(&mut self, ctx: &Context, path: PathBuf, options: ImportOptions) {
        let label = format!("Opening {}", file_name(&path));
        self.asked += 1;
        let order = self.asked;
        let color = self.settings.color.clone();
        self.jobs.spawn(ctx, label, move || {
            let mut result = io::open_with(&path, &options);
            let project = matches!(SaveKind::of(&path), Some(SaveKind::Project));
            let asked = match &mut result {
                Ok(loaded) => color_settings::arrive(&color, &mut loaded.doc, project),
                Err(_) => None,
            };
            Box::new(move |app: &mut PhotogonApp| match result {
                Ok(loaded) => {
                    app.remember_file(&path);
                    let name = file_name(&path);
                    // Save must not write over a PSD that lost something on
                    // the way in, or over a kind of file that is only read.
                    let mut notes = loaded.warnings;
                    let changed = super::linked::notes(&loaded.doc);
                    let kind = SaveKind::of(&path);
                    let psd = matches!(kind, Some(SaveKind::Psd | SaveKind::Psb));
                    let lossy = psd && !notes.is_empty();
                    let keep = kind.is_some_and(SaveKind::writes_back) && !lossy;
                    if lossy {
                        notes.push(
                            "Save asks for a new file, leaving the original as it is.".into(),
                        );
                    }
                    notes.extend(changed);
                    let tab = (loaded.doc, name, keep.then(|| path.clone()));
                    app.add_tab_in_order(tab, order);
                    let added = app.tabs.iter_mut().find(|t| t.asked == Some(order));
                    if let (Some(tab), Some(before)) = (added, loaded.before) {
                        let label = format!("Convert to {}", tab.doc.info.mode.label());
                        tab.history.commit(&label, &before, &tab.doc);
                        tab.mark_saved(tab.history.state());
                    }
                    let added = app.tabs.iter_mut().find(|t| t.asked == Some(order));
                    if let Some(tab) = added {
                        tab.source = Some((path, options));
                        app.profile_queue.extend(asked.map(|a| (tab.id, a)));
                    }
                    app.warn("Opened with some changes", notes);
                    if app.dialog.is_none() {
                        app.ask_about_profiles();
                    }
                }
                Err(e) => {
                    app.settings.recent.retain(|p| p != &path);
                    app.warn("Could not open the file", vec![e.to_string()]);
                }
            })
        });
    }

    /// Files waiting to be asked about come up one at a time.
    pub(crate) fn ask_the_next_question(&mut self) {
        if self.dialog.is_none() && !self.import_queue.is_empty() {
            let next = self.import_queue.remove(0);
            self.dialog = Some(Dialog::Import(Box::new(next)));
        }
        if self.dialog.is_none() {
            self.ask_about_profiles();
        }
    }

    /// Shows a message dialog if there is anything to say.
    pub fn warn(&mut self, title: &str, lines: Vec<String>) {
        if !lines.is_empty() {
            crate::report::remember(&format!("{title}: {}", lines.join("; ")));
            self.dialog = Some(Dialog::message(title, lines));
        }
    }
}
