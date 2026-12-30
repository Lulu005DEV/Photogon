//! A file dropped on the window.

use super::App;

#[derive(Debug)]
struct Dropped(std::path::PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

pub fn drop_file(h: &mut App, path: std::path::PathBuf) {
    let files = &mut h.input_mut().dropped_files;
    files.push(std::sync::Arc::new(Dropped(path)));
}
