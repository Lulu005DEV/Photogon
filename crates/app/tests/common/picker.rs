//! A file picker for tests.

use std::path::PathBuf;

use photogon::files::{FilePicker, Filter};

/// Answers every file dialog with the same path.
pub struct FixedPicker(pub PathBuf);

impl FilePicker for FixedPicker {
    fn open(&mut self, _: Option<&eframe::Frame>) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn open_brushes(&mut self, _: Option<&eframe::Frame>) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn open_lookup(&mut self, _: Option<&eframe::Frame>) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn open_folder(&mut self, _: Option<&eframe::Frame>) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn open_kind(&mut self, _: Option<&eframe::Frame>, _: &[Filter]) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn open_several(&mut self, _: Option<&eframe::Frame>) -> Vec<PathBuf> {
        vec![self.0.clone()]
    }

    fn save(&mut self, _: Option<&eframe::Frame>, _: &str, _: &[Filter]) -> Option<PathBuf> {
        Some(self.0.clone())
    }
}
