//! Save, Save As and Save a Copy. A flat picture goes back to its own file
//! as long as that file can hold everything in it.

use std::path::{Path, PathBuf};

use egui::Context;
use photogon_core::Document;
use photogon_core::io::{SaveKind, SaveTarget, save_target, would_lose};

use super::{Filter, file_name};
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, SaveOptions, stem};

/// A save on its way: which tab, where to, and what happens after it.
#[derive(Clone, Debug)]
pub struct SaveJob {
    pub tab: u64,
    pub path: PathBuf,
    pub close: bool,
    /// The tab stays with its own file and stays unsaved.
    pub copy: bool,
}

/// The type list, with `first` on top.
pub(super) fn filters(
    kinds: impl Iterator<Item = SaveKind>,
    first: Option<SaveKind>,
) -> Vec<Filter> {
    // The one a picture has is offered even where it was taken off the list.
    let rest = kinds.filter(|k| Some(*k) != first);
    let kinds: Vec<SaveKind> = first.into_iter().chain(rest).collect();
    kinds.into_iter().map(SaveKind::filter).collect()
}

/// Gives a name without a known ending the one of `kind`.
pub(super) fn with_ending(path: PathBuf, kind: SaveKind) -> PathBuf {
    if SaveKind::of(&path).is_some() {
        return path;
    }
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".");
    name.push(kind.filter().1[0]);
    path.with_file_name(name)
}

/// Why a flat file will not do, in words.
fn because(lost: &[&str], path: &Path) -> String {
    let ending = photogon_core::io::extension(path).to_uppercase();
    format!("{ending} cannot hold {}.", lost.join(" or "))
}

impl PhotogonApp {
    pub(super) fn save_tab(
        &mut self,
        ctx: &Context,
        parent: Option<&eframe::Frame>,
        id: u64,
        choose: bool,
        close: bool,
    ) {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        tab.finish_gesture();
        let inside = tab.path.is_none() && !choose;
        if inside && self.save_inside(id, close) {
            return;
        }
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        let own = tab.path.clone().filter(|_| !choose);
        if let Some(path) = own {
            let kind = SaveKind::of(&path).unwrap_or(SaveKind::Project);
            let lost = would_lose(&tab.doc, kind);
            if lost.is_empty() {
                let job = SaveJob {
                    tab: id,
                    path,
                    close,
                    copy: false,
                };
                let known = tab.save_as.filter(|t| t.kind == kind);
                return self.ask_or_save(ctx, job, kind, known);
            }
            self.status = because(&lost, &path);
        }
        self.save_as(ctx, parent, id, close);
    }

    /// Asks where to, among the kinds of file that keep layers; or among all
    /// kinds, if Preferences say so.
    fn save_as(&mut self, ctx: &Context, parent: Option<&eframe::Frame>, id: u64, close: bool) {
        let all = self.settings.view.legacy_save_as;
        let Some(tab) = self.tabs.iter().find(|t| t.id == id) else {
            return;
        };
        let now = tab.path.as_deref().and_then(SaveKind::of);
        let keep = now.filter(|k| {
            (k.layered() || all) && k.writes_back() && would_lose(&tab.doc, *k).is_empty()
        });
        let first = keep.unwrap_or(SaveKind::Project);
        let ending = first.filter().1[0];
        let suggested = format!("{}.{ending}", stem(&tab.name));
        let listed = self.settings.save_formats.listed().into_iter();
        let kinds = listed.filter(|k| all || k.layered() || Some(*k) == keep);
        let list = filters(kinds, Some(first));
        let Some(path) = self.picker.save(parent, &suggested, &list) else {
            return self.stop_closing();
        };
        let path = with_ending(path, first);
        let kind = SaveKind::of(&path).unwrap_or(first);
        let Some(tab) = self.tabs.iter().find(|t| t.id == id) else {
            return;
        };
        // A picture that a flat file cannot hold is written as a copy, so
        // that the open one keeps its layers.
        let copy = !would_lose(&tab.doc, kind).is_empty();
        let job = SaveJob {
            tab: id,
            path,
            close: close && !copy,
            copy,
        };
        self.ask_or_save(ctx, job, kind, None);
    }

    /// Writes the document to another file. The tab keeps its own file, name
    /// and unsaved state.
    pub(super) fn save_copy(&mut self, ctx: &Context, parent: Option<&eframe::Frame>, id: u64) {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        tab.finish_gesture();
        let first = tab.path.as_deref().and_then(SaveKind::of);
        let first = first
            .filter(|k| k.writes_back())
            .unwrap_or(SaveKind::Project);
        let suggested = format!("{} copy.{}", stem(&tab.name), first.filter().1[0]);
        let listed = self.settings.save_formats.listed();
        let list = filters(listed.into_iter(), Some(first));
        let Some(path) = self.picker.save(parent, &suggested, &list) else {
            return;
        };
        let path = with_ending(path, first);
        let kind = SaveKind::of(&path).unwrap_or(first);
        let job = SaveJob {
            tab: id,
            path,
            close: false,
            copy: true,
        };
        self.ask_or_save(ctx, job, kind, None);
    }

    /// Shows the format's options, unless it has none or they were chosen
    /// for this picture before.
    fn ask_or_save(
        &mut self,
        ctx: &Context,
        job: SaveJob,
        kind: SaveKind,
        known: Option<SaveTarget>,
    ) {
        let layers = self
            .tabs
            .iter()
            .find(|t| t.id == job.tab)
            .is_some_and(|t| would_lose(&t.doc, SaveKind::Png).contains(&"layers"));
        let mut target = known.unwrap_or_else(|| SaveTarget::new(kind));
        if known.is_none() && kind == SaveKind::Tiff {
            target.options.tiff_layers = layers;
        }
        if kind.asks() && known.is_none() {
            let dialog = SaveOptions::new(job, target, layers);
            self.dialog = Some(Dialog::SaveOptions(Box::new(dialog)));
        } else {
            self.write_save(ctx, job, target);
        }
    }

    /// Writes the file in the background.
    pub fn write_save(&mut self, ctx: &Context, job: SaveJob, target: SaveTarget) {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == job.tab) else {
            return;
        };
        if !job.copy {
            tab.save_as = Some(target);
        }
        let (doc, state) = (tab.doc.clone(), tab.history.state());
        let label = format!("Saving {}", file_name(&job.path));
        self.jobs.spawn(ctx, label, move || {
            let result = save_target(&doc, &job.path, &target);
            let lost = lost_for_good(&doc, &target);
            Box::new(move |app: &mut PhotogonApp| match result {
                Ok(notes) => app.saved(&job, state, if lost { notes } else { Vec::new() }),
                Err(e) => {
                    app.stop_closing();
                    app.warn("Could not save", vec![e.to_string()]);
                }
            })
        });
    }

    fn saved(&mut self, job: &SaveJob, state: u64, mut notes: Vec<String>) {
        let name = file_name(&job.path);
        if !notes.is_empty() {
            notes.push("Save a Photogon project too, to keep everything.".into());
            // Stay open so that the project can still be saved.
            self.quitting = false;
            self.updates.stay();
        }
        if job.copy {
            self.status = format!("Saved a copy as {name}");
            return self.warn("The copy is missing some things", notes);
        }
        if let Some(i) = self.tabs.iter().position(|t| t.id == job.tab) {
            let tab = &mut self.tabs[i];
            tab.name.clone_from(&name);
            tab.path = Some(job.path.clone());
            tab.source = Some((job.path.clone(), Default::default()));
            tab.mark_saved(state);
            self.forget_recovery(job.tab);
            self.remember_file(&job.path);
            // Keep the tab if the save lost something.
            if job.close && notes.is_empty() {
                self.close_tab(i);
            }
        }
        self.status = format!("Saved {name}");
        self.warn("Saved, but some things could not be written", notes);
    }

    /// A save that was called off also calls off closing and quitting.
    pub fn stop_closing(&mut self) {
        self.quitting = false;
        self.updates.stay();
        self.closing.clear();
    }
}

/// Whether the notes of a writer are worth a message: for a flat picture in a
/// flat file they only describe the format.
fn lost_for_good(doc: &Document, target: &SaveTarget) -> bool {
    target.format().is_none() || !would_lose(doc, target.kind).is_empty()
}
