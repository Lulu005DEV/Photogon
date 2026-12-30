//! Place Linked, and what can be done with linked smart objects: reading
//! their files again, pointing them at another file and embedding them.

use std::path::PathBuf;

use egui::Context;
use photogon_core::doc::{Link, LinkState};
use photogon_core::{Document, io};

use super::file_name;
use crate::app::PhotogonApp;
use crate::commands::Command;

/// Says which linked files are not as they were.
pub(super) fn notes(doc: &Document) -> Vec<String> {
    let names = |state, what: &str| -> Vec<String> {
        let found = doc.links(state).into_iter();
        found
            .map(|(_, p)| format!("{} {what}", p.display()))
            .collect()
    };
    let mut out = names(
        LinkState::Changed,
        "has changed. Layer > Smart Objects > Update Modified Content reads it again.",
    );
    out.extend(names(
        LinkState::Missing,
        "is missing. Layer > Smart Objects > Relink to File finds it.",
    ));
    out
}

pub fn enabled(command: Command, app: &PhotogonApp) -> bool {
    let Some(tab) = app.tab().filter(|_| !app.jobs.is_busy()) else {
        return false;
    };
    let source = tab.doc.active.and_then(|id| tab.doc.source_of(id));
    match command {
        Command::EmbedLinked => source.is_some_and(|s| s.link.is_some()),
        Command::UpdateLinked => tab.doc.extras.sources.iter().any(|s| s.link.is_some()),
        Command::ReplaceContents | Command::EditContents => source.is_some(),
        _ => true,
    }
}

/// Whether the active layer's original is a file of its own.
pub fn is_linked(app: &PhotogonApp) -> bool {
    let source = app
        .tab()
        .and_then(|t| t.doc.source_of(t.doc.active?).cloned());
    source.is_some_and(|s| s.link.is_some())
}

impl PhotogonApp {
    pub(super) fn update_linked(&mut self, ctx: &Context) {
        let Some(tab) = self.tab() else {
            return;
        };
        let changed = tab.doc.links(LinkState::Changed);
        if changed.is_empty() {
            self.status = "Every linked file is as it was.".into();
            return;
        }
        self.edit_job_missing(
            ctx,
            "Update Smart Object",
            "the linked files could not be read.",
            move |doc| {
                let mut notes = Vec::new();
                let mut done = false;
                for (id, path) in changed {
                    match read(doc, id, &path) {
                        Ok(()) => done = true,
                        Err(e) => notes.push(format!("{}: {e}", file_name(&path))),
                    }
                }
                done.then_some(notes)
            },
        );
    }

    /// Puts another file into the active smart object; a linked one is then
    /// linked to that file.
    pub(super) fn replace_contents(&mut self, ctx: &Context, path: PathBuf) {
        let source = self.tab().and_then(|t| {
            t.doc
                .source_of(t.doc.active?)
                .map(|s| (s.id, s.link.is_some()))
        });
        let Some((id, linked)) = source else {
            return;
        };
        self.edit_job_missing(
            ctx,
            "Replace Contents",
            "the file could not be read.",
            move |doc| {
                read(doc, id, &path).ok()?;
                if !linked {
                    doc.set_link(id, None);
                }
                Some(Vec::new())
            },
        );
    }

    pub fn embed_linked(&mut self) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let source = tab.doc.active.and_then(|id| tab.doc.source_of(id));
        if let Some(id) = source.map(|s| s.id) {
            tab.edit("Embed Linked", |doc| doc.set_link(id, None));
        }
    }
}

/// Reads a file into original `id` and links it to that file.
fn read(doc: &mut Document, id: u32, path: &std::path::Path) -> Result<(), io::IoError> {
    let picture = io::open(path)?.doc;
    let name = file_name(&path.with_extension(""));
    doc.replace_source(id, &picture, &name);
    doc.set_link(id, Link::to(path));
    Ok(())
}
