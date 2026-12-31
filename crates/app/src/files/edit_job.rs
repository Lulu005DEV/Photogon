//! Slow document edits run off the UI thread and arrive as one undo step.

use egui::Context;
use photogon_core::Document;

use crate::app::PhotogonApp;
use crate::color_picker::typed;

impl PhotogonApp {
    /// Runs `edit` on a copy of the current document in the background.
    /// Returning false means there was nothing to do.
    pub fn edit_job(
        &mut self,
        ctx: &Context,
        label: &'static str,
        edit: impl FnOnce(&mut Document) -> bool + Send + 'static,
    ) {
        self.edit_job_notes(ctx, label, move |doc| edit(doc).then(Vec::new));
    }

    /// Like `edit_job`, but the edit can say what else it did (flattened the
    /// layers, reduced the bit depth); those notes go to the status bar.
    /// `None` means there was nothing to do.
    pub fn edit_job_notes(
        &mut self,
        ctx: &Context,
        label: &'static str,
        edit: impl FnOnce(&mut Document) -> Option<Vec<String>> + Send + 'static,
    ) {
        self.edit_job_missing(ctx, label, "nothing to change on this layer.", edit);
    }

    /// Like `edit_job_notes`, with the words to show when the edit finds
    /// nothing to do (for example "no sky found").
    pub fn edit_job_missing(
        &mut self,
        ctx: &Context,
        label: &'static str,
        missing: &'static str,
        edit: impl FnOnce(&mut Document) -> Option<Vec<String>> + Send + 'static,
    ) {
        self.edit_aside(ctx, label, edit, move |app, notes, put| {
            let Some(notes) = notes else {
                app.notice(format!("{label}: {missing}"));
                return;
            };
            if put(app) && !notes.is_empty() {
                app.status = format!("{label}: {}", notes.join(" "));
            }
        });
    }

    /// Like `edit_job_notes`, for an edit that can fail and say why. One
    /// undo step is made if it works; on failure the document is untouched
    /// and the reason goes to the status bar.
    pub fn edit_job_try(
        &mut self,
        ctx: &Context,
        label: &'static str,
        edit: impl FnOnce(&mut Document) -> Result<Vec<String>, String> + Send + 'static,
    ) {
        self.edit_aside(ctx, label, edit, move |app, result, put| match result {
            Err(why) => app.status = format!("{label} stopped: {why}"),
            Ok(notes) => {
                if put(app) {
                    app.status = if notes.is_empty() {
                        format!("{label} finished.")
                    } else {
                        format!("{label}: {}", notes.join(" "))
                    };
                }
            }
        });
    }

    /// Runs `edit` on a copy of the document beside the window, and `end` when
    /// it is through. `end` is given what came out and a way to put the copy
    /// in the document's place as one undo step; that is false, and says so,
    /// when the document changed in the meantime.
    fn edit_aside<R: Send + 'static>(
        &mut self,
        ctx: &Context,
        label: &'static str,
        edit: impl FnOnce(&mut Document) -> R + Send + 'static,
        end: impl FnOnce(&mut Self, R, &mut dyn FnMut(&mut Self) -> bool) + Send + 'static,
    ) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        tab.finish_gesture();
        typed::teach(&mut tab.doc);
        let plate = tab.only_channel();
        let id = tab.id;
        let state = tab.history.state();
        let before = tab.doc.clone();
        self.jobs.spawn_held(ctx, label, move || {
            let mut doc = before.clone();
            let result = edit(&mut doc);
            doc.match_depth();
            if let Some(plate) = plate {
                doc.keep_channel(&before, plate);
            }
            Box::new(move |app: &mut Self| {
                if !app.tabs.iter().any(|t| t.id == id) {
                    return;
                }
                let mut done = Some(doc);
                end(app, result, &mut |app| {
                    let tab = app.tabs.iter_mut().find(|t| t.id == id);
                    let (Some(tab), Some(doc)) = (tab, done.take()) else {
                        return false;
                    };
                    if tab.history.state() != state {
                        app.status = format!("{label} was discarded: the document changed.");
                        return false;
                    }
                    tab.history.commit(label, &before, &doc);
                    tab.doc = doc;
                    true
                });
            })
        });
    }
}
