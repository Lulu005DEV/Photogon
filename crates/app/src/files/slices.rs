//! Exporting each slice of a document as a file of its own.

use egui::Context;
use photogon_core::io::slices::export_slices;

use super::file_name;
use crate::app::PhotogonApp;

const PNG: [(&str, &[&str]); 1] = [("PNG image", &["png"])];

impl PhotogonApp {
    /// Asks for a name, then writes `name_slice.ext` for every slice into the
    /// same folder. Each slice keeps its own format.
    pub(super) fn export_slices(&mut self, ctx: &Context, parent: Option<&eframe::Frame>, id: u64) {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        tab.finish_gesture();
        if tab.doc.extras.marks.slices.is_empty() {
            return;
        }
        let doc = tab.doc.clone();
        let suggested = std::path::Path::new(&tab.name).with_extension("png");
        let Some(path) = self.picker.save(parent, &file_name(&suggested), &PNG) else {
            return;
        };
        let folder = path.parent().map(std::path::Path::to_path_buf);
        let stem = path
            .file_stem()
            .map_or_else(|| "slice".to_owned(), |s| s.to_string_lossy().into_owned());
        self.jobs.spawn(ctx, "Exporting slices", move || {
            let result = export_slices(&doc, &folder.unwrap_or_default(), &stem);
            Box::new(move |app: &mut PhotogonApp| match result {
                Ok(done) => {
                    app.status = format!("Exported {} slices", done.files.len());
                    app.warn("Exported", done.notes);
                }
                Err(e) => app.warn("Could not export the slices", vec![e.to_string()]),
            })
        });
    }
}
