//! Edit Contents: a smart object's inside in a tab of its own, and back.

use egui::Context;
use photogon_core::io::{SaveKind, SaveTarget, save_target};

use super::file_name;
use super::save::{filters, with_ending};
use crate::app::PhotogonApp;

impl PhotogonApp {
    /// Opens what is inside the active smart object. Saving that tab puts it
    /// back. A linked one opens its file instead.
    pub fn edit_contents(&mut self, ctx: &Context) {
        let Some(tab) = self.tab() else {
            return;
        };
        let Some(source) = tab.doc.active.and_then(|id| tab.doc.source_of(id)) else {
            return;
        };
        if let Some(link) = &source.link {
            let path = link.path.clone();
            return self.open_path(ctx, path);
        }
        let home = (tab.id, source.id);
        let name = format!("{}.photogon", source.name);
        if let Some(open) = self.tabs.iter().position(|t| t.inside == Some(home)) {
            return self.switch_to(open);
        }
        let Some(doc) = tab.doc.contents(source.id) else {
            return;
        };
        self.add_tab(doc, name, None);
        if let Some(tab) = self.tab_mut() {
            tab.inside = Some(home);
        }
        self.status =
            crate::settings::keys("Save (Ctrl+S) puts the changes back into the smart object.");
    }

    /// Writes what is inside the active smart object to a file. A linked one
    /// is copied as it is.
    pub(super) fn export_contents(&mut self, ctx: &Context, parent: Option<&eframe::Frame>) {
        let Some(tab) = self.tab() else {
            return;
        };
        let Some(source) = tab.doc.active.and_then(|id| tab.doc.source_of(id)) else {
            return;
        };
        let Some(doc) = tab.doc.contents(source.id) else {
            return;
        };
        let first = if source.contents.is_some() {
            SaveKind::Project
        } else {
            SaveKind::Png
        };
        let linked = source.link.as_ref().map(|l| l.path.clone());
        let ending = linked.as_deref().map_or_else(
            || first.filter().1[0].to_owned(),
            photogon_core::io::extension,
        );
        let name = format!("{}.{ending}", source.name);
        let list = filters(SaveKind::ALL.into_iter(), Some(first));
        let Some(path) = self.picker.save(parent, &name, &list) else {
            return;
        };
        let path = with_ending(path, first);
        let target = SaveTarget::new(SaveKind::of(&path).unwrap_or(first));
        self.jobs.spawn(ctx, "Exporting the contents", move || {
            let as_it_is = linked.filter(|from| {
                photogon_core::io::extension(from) == photogon_core::io::extension(&path)
            });
            let result = match as_it_is {
                Some(from) => std::fs::copy(from, &path)
                    .map(|_| Vec::new())
                    .map_err(|e| e.to_string()),
                None => save_target(&doc, &path, &target).map_err(|e| e.to_string()),
            };
            Box::new(move |app: &mut PhotogonApp| match result {
                Ok(_) => app.status = format!("Exported {}", file_name(&path)),
                Err(e) => app.warn("Could not export", vec![e]),
            })
        });
    }

    /// Saves a tab that holds a smart object's inside into that object.
    /// False if it is not one, or its picture was closed.
    pub(super) fn save_inside(&mut self, id: u64, close: bool) -> bool {
        let Some(tab) = self.tabs.iter().find(|t| t.id == id) else {
            return false;
        };
        let Some((home, source)) = tab.inside else {
            return false;
        };
        let (doc, state) = (tab.doc.clone(), tab.history.state());
        let Some(at) = self.tabs.iter().position(|t| t.id == home) else {
            return false;
        };
        let done = self.tabs[at].edit("Edit Contents", |d| d.put_contents(source, &doc));
        if !done {
            return false;
        }
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.mark_saved(state);
        }
        self.status = format!("Updated the smart object in {}", self.tabs[at].name);
        if close && let Some(at) = self.tabs.iter().position(|t| t.id == id) {
            self.close_tab(at);
        }
        true
    }
}
