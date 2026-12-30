//! Photoshop brush files: reading them into the library and writing brushes
//! of the library to one.

use std::path::Path;

use photogon_core::paint::abr::{read_abr, write_abr};
use photogon_core::paint::preset::{BrushPreset, slug};

use crate::app::PhotogonApp;

/// Largest brush file read.
const MAX_BYTES: u64 = 1024 * 1024 * 1024;

impl PhotogonApp {
    pub(super) fn import_brushes(&mut self, parent: Option<&eframe::Frame>) {
        let Some(path) = self.picker.open_brushes(parent) else {
            return;
        };
        let lines = self.read_brush_file(&path);
        self.warn("Import Brushes", lines);
    }

    /// Adds the brushes of the file to the library; returns what to tell the
    /// person.
    pub(super) fn read_brush_file(&mut self, path: &Path) -> Vec<String> {
        let stem = path
            .file_stem()
            .map_or_else(|| "Brushes".into(), |s| s.to_string_lossy().into_owned());
        let too_big = std::fs::metadata(path).is_ok_and(|m| m.len() > MAX_BYTES);
        if too_big {
            return vec!["That brush file is over 1 GB and was not read.".to_owned()];
        }
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => return vec![format!("The brush file could not be opened: {e}")],
        };
        let file = match read_abr(&bytes, &stem) {
            Ok(f) => f,
            Err(why) => return vec![why],
        };
        let mut lines = Vec::new();
        let mut taken: Vec<String> = Vec::new();
        for mut brush in file.brushes {
            // Brushes in no folder of their own go into one with the file's
            // name.
            if brush.folder.is_empty() {
                brush.folder.clone_from(&stem);
            }
            brush.name = self.brushes.name_for(&brush.name, &brush.folder, &taken);
            taken.push(slug(&brush.name));
            lines.extend(self.brushes.add(brush));
        }
        let added = taken.len();
        let word = if added == 1 { "brush" } else { "brushes" };
        let first = format!("Added {added} {word} from {stem}. They are in the Brushes panel.");
        lines.insert(0, first);
        lines.extend(shortened(file.notes));
        lines
    }

    /// Writes the named brushes, in the order the panel has them.
    pub(super) fn export_brushes(&mut self, parent: Option<&eframe::Frame>, names: &[String]) {
        let listed = self
            .brushes
            .folders()
            .into_iter()
            .flat_map(|(folder, list)| {
                list.into_iter().map(move |mut b| {
                    b.preset.folder.clone_from(&folder);
                    b.preset
                })
            });
        let mut brushes: Vec<BrushPreset> = listed.filter(|p| names.contains(&p.name)).collect();
        // One of yours may have the name of a library brush.
        if names.len() == 1 && brushes.len() > 1 {
            brushes.drain(..brushes.len() - 1);
        }
        let Some(first) = brushes.first() else {
            self.status = "There are no brushes to export.".into();
            return;
        };
        let stem = match brushes.len() {
            1 => &first.name,
            _ if brushes.iter().all(|b| b.folder == first.folder) => &first.folder,
            _ => "Brushes",
        };
        let name = format!("{}.abr", stem.replace(['/', '\\', ':'], "-"));
        let kinds = [("Photoshop brushes", &["abr"][..])];
        let Some(path) = self.picker.save(parent, &name, &kinds) else {
            return;
        };
        match std::fs::write(&path, write_abr(&brushes)) {
            Ok(()) => {
                self.status = match brushes.len() {
                    1 => "1 brush exported.".to_owned(),
                    n => format!("{n} brushes exported."),
                };
            }
            Err(e) => self.warn(
                "Export Brushes",
                vec![format!("It could not be written: {e}")],
            ),
        }
    }
}

/// The first few notes, and how many more there are.
fn shortened(mut notes: Vec<String>) -> Vec<String> {
    const MOST: usize = 12;
    if notes.len() > MOST {
        let more = notes.len() - MOST;
        notes.truncate(MOST);
        notes.push(format!("… and {more} more like these."));
    }
    notes
}
