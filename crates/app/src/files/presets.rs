//! Preset files of Photoshop: gradients, patterns, styles, shapes, swatches
//! and brushes go to their panels, however the file is opened.

use std::path::Path;

use photogon_core::io::presets::{self, Presets};

use super::file_name;
use crate::app::PhotogonApp;
use crate::workspace::layout::PanelId;

const BRUSHES: &str = "abr";
const KINDS: [(&str, &[&str]); 1] = [(
    "Presets",
    &["abr", "grd", "pat", "asl", "csh", "aco", "ase", "act"],
)];
/// The largest file that is read.
const MOST: u64 = 1024 * 1024 * 1024;

fn ending(path: &Path) -> String {
    let ending = path.extension().map(|e| e.to_string_lossy().to_lowercase());
    ending.unwrap_or_default()
}

/// Whether a file holds presets and no picture.
pub(super) fn is_preset(path: &Path) -> bool {
    let ending = ending(path);
    ending == BRUSHES || presets::ENDINGS.contains(&ending.as_str())
}

impl PhotogonApp {
    pub(super) fn import_presets(&mut self, parent: Option<&eframe::Frame>) {
        if let Some(path) = self.picker.open_kind(parent, &KINDS) {
            self.take_presets(&path);
        }
    }

    /// Reads the file into the libraries and opens the panel that has them.
    pub(super) fn take_presets(&mut self, path: &Path) {
        if ending(path) == BRUSHES {
            let lines = self.read_brush_file(path);
            self.open_panel(PanelId::Brushes);
            self.warn("Import Brushes", lines);
            return;
        }
        let small = std::fs::metadata(path).is_ok_and(|m| m.len() <= MOST);
        let bytes = match std::fs::read(path) {
            Ok(b) if small => b,
            Ok(_) => return self.warn("Import Presets", vec!["That file is over 1 GB.".into()]),
            Err(e) => return self.warn("Import Presets", vec![format!("{e}")]),
        };
        match presets::read(&bytes, &ending(path)) {
            Ok(made) => self.keep_presets(made, &file_name(path)),
            Err(why) => self.warn("Import Presets", vec![why]),
        }
    }

    fn keep_presets(&mut self, made: Presets, from: &str) {
        let count = made.count();
        let mut notes: Vec<Option<String>> = Vec::new();
        let (what, panel) = match made {
            Presets::Gradients(all) => {
                notes.extend(all.into_iter().map(|g| self.gradients.add(g)));
                ("gradients", PanelId::Gradients)
            }
            Presets::Patterns(all) => {
                notes.extend(all.into_iter().map(|p| self.patterns.add(p)));
                ("patterns", PanelId::Patterns)
            }
            Presets::Styles(all) => {
                for style in all {
                    let note = self.keep_style_with(style.name, style.effects, style.patterns);
                    notes.push(note);
                }
                ("styles", PanelId::Styles)
            }
            Presets::Shapes(all) => {
                all.into_iter().for_each(|s| self.shapes.add(s));
                notes.push(self.shapes.write());
                ("shapes", PanelId::Shapes)
            }
            Presets::Swatches(all) => {
                notes.push(self.swatches.add_all(all));
                ("swatches", PanelId::Swatches)
            }
        };
        self.open_panel(panel);
        self.status = format!("Added {count} {what} from {from}.");
        let notes: Vec<String> = notes.into_iter().flatten().collect();
        if !notes.is_empty() {
            self.warn("Import Presets", notes);
        }
    }
}
