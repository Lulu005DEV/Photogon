//! The list of files that several dialogs of the Automate menu begin with.

use std::path::PathBuf;

use egui::{Button, ScrollArea, Ui};

use crate::app::PhotogonApp;
use crate::files::file_name;

#[derive(Default)]
pub struct FileList {
    pub files: Vec<PathBuf>,
    /// The file picked in the list.
    picked: Option<usize>,
    note: Option<String>,
}

impl FileList {
    /// Whether there are at least `least` files; says so when not.
    pub fn has(&mut self, least: usize) -> bool {
        let enough = self.files.len() >= least;
        if !enough {
            self.note = Some(if least == 1 {
                "Choose the files first.".to_owned()
            } else {
                format!("Choose at least {least} files first.")
            });
        }
        enough
    }

    pub fn show(&mut self, app: &mut PhotogonApp, ui: &mut Ui, height: f32) {
        ui.strong("Source Files");
        ui.horizontal_top(|ui| {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(310.0);
                ScrollArea::vertical()
                    .id_salt("file-list")
                    .min_scrolled_height(height)
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| ui.vertical(|ui| self.rows(ui)));
            });
            ui.vertical(|ui| self.buttons(app, ui));
        });
        if let Some(note) = &self.note {
            ui.colored_label(ui.visuals().warn_fg_color, note);
        }
    }

    fn rows(&mut self, ui: &mut Ui) {
        for (n, file) in self.files.iter().enumerate() {
            let here = self.picked == Some(n);
            let row = ui.selectable_label(here, file_name(file));
            if row.on_hover_text(file.display().to_string()).clicked() {
                self.picked = Some(n);
            }
        }
    }

    fn buttons(&mut self, app: &mut PhotogonApp, ui: &mut Ui) {
        let mut more = Vec::new();
        if ui.button("Browse…").clicked() {
            more = app.picker.open_several(None);
        }
        let folder = ui
            .button("Folder…")
            .on_hover_text("Every picture in a folder");
        if folder.clicked()
            && let Some(folder) = app.picker.open_folder(None)
        {
            more = photogon_core::automate::collect(&[folder], false);
        }
        let open: Vec<PathBuf> = app.tabs.iter().filter_map(|t| t.path.clone()).collect();
        if ui
            .add_enabled(!open.is_empty(), Button::new("Add Open Files"))
            .on_disabled_hover_text("No open picture has a file")
            .clicked()
        {
            more = open;
        }
        more.retain(|f| !self.files.contains(f));
        if !more.is_empty() {
            self.files.extend(more);
            self.note = None;
        }
        let picked = self.picked.filter(|&n| n < self.files.len());
        if let Some(n) = self.moving(ui, picked) {
            self.picked = Some(n);
        }
        if ui
            .add_enabled(picked.is_some(), Button::new("Remove"))
            .clicked()
            && let Some(n) = picked
        {
            self.files.remove(n);
        }
    }

    /// The order is the order on the page.
    fn moving(&mut self, ui: &mut Ui, picked: Option<usize>) -> Option<usize> {
        let mut to = None;
        ui.horizontal(|ui| {
            let up = picked.filter(|n| *n > 0).map(|n| (n, n - 1));
            let down = picked
                .filter(|n| n + 1 < self.files.len())
                .map(|n| (n, n + 1));
            for (way, name) in [(up, "Up"), (down, "Down")] {
                if ui.add_enabled(way.is_some(), Button::new(name)).clicked() {
                    to = way;
                }
            }
        });
        let (from, to) = to?;
        self.files.swap(from, to);
        Some(to)
    }
}
