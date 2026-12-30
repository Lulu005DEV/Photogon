//! The open documents: adding, naming, ordering, showing and closing them.

use std::path::PathBuf;

use photogon_core::Document;

use crate::app::PhotogonApp;
use crate::panels::layers::{LayerPanel, Thumbnails};
use crate::session::Tab;

impl PhotogonApp {
    /// Opens a document in a new tab and switches to it.
    pub fn add_tab(&mut self, doc: Document, name: String, path: Option<PathBuf>) {
        let id = self.next_tab;
        self.next_tab += 1;
        let mut tab = Tab::new(id, doc, name, path);
        tab.history.set_limit(self.settings.history_limit);
        self.tabs.push(tab);
        self.switch_to(self.tabs.len() - 1);
    }

    /// Adds a file's tab where it belongs among the files asked for with it:
    /// they are read side by side, and a small one is done before a big one.
    /// The last one asked for ends in front.
    pub fn add_tab_in_order(&mut self, tab: (Document, String, Option<PathBuf>), order: u64) {
        let later = |t: &Tab| t.asked.is_some_and(|other| other > order);
        let place = self.tabs.iter().position(later);
        let shown = self.current;
        self.add_tab(tab.0, tab.1, tab.2);
        let last = self.tabs.len() - 1;
        self.tabs[last].asked = Some(order);
        if let Some(place) = place {
            let tab = self.tabs.remove(last);
            self.tabs.insert(place, tab);
            self.switch_to(if shown >= place { shown + 1 } else { shown });
        }
    }

    /// The name of the next new picture.
    pub fn untitled_name(&self) -> String {
        format!("Untitled-{}", self.next_untitled)
    }

    /// Adds a new picture under `name`, or the next "Untitled" one.
    pub fn new_named(&mut self, doc: Document, name: Option<String>) {
        let name = name.unwrap_or_else(|| self.untitled_name());
        self.next_untitled += 1;
        self.add_tab(doc, name, None);
    }

    pub fn new_untitled(&mut self, doc: Document) {
        self.new_named(doc, None);
    }

    /// Shows another tab. Layer ids repeat between documents, so per-layer
    /// interface state is reset.
    pub fn switch_to(&mut self, index: usize) {
        self.end_sessions();
        if index != self.current && !self.jobs.is_busy() {
            self.leave_channel();
        }
        self.current = index;
        self.tools.reset();
        self.layer_panel = LayerPanel::default();
        self.thumbnails = Thumbnails::default();
    }

    /// Finishes any text editing and abandons any unapplied transform.
    pub fn end_sessions(&mut self) {
        crate::tools::finish_text(self);
        self.transform = None;
        self.refining = None;
        self.develop = None;
        self.stage = None;
        self.gradient = None;
        self.cancel_preview();
    }

    pub fn close_tab(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.end_sessions();
            self.forget_recovery(self.tabs[index].id);
            self.tabs.remove(index);
            self.renderer.forget();
            if self.current > index || self.current >= self.tabs.len() {
                self.current = self.current.saturating_sub(1);
            }
            self.switch_to(self.current);
        }
    }
}

impl Tab {
    /// Fit Layer(s) on Screen: the chosen layers fill the window.
    pub fn show_layers(&mut self, now: Option<f64>) {
        let bounds = self
            .targets()
            .into_iter()
            .map(|id| self.doc.content_bounds(id))
            .filter(|b| !b.is_empty())
            .reduce(|a, b| a.union(b));
        // An adjustment has no place of its own.
        let r = bounds.unwrap_or_else(|| self.doc.canvas());
        let area = egui::Rect::from_min_max(
            egui::pos2(r.x as f32, r.y as f32),
            egui::pos2(r.right() as f32, r.bottom() as f32),
        );
        self.view.glide(now, |v| v.show_area(area));
    }
}
