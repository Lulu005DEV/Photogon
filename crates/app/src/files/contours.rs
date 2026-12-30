//! Contour files: loading them into the ones you keep, and saving those.

use photogon_core::io::contours;

use crate::app::PhotogonApp;

const KINDS: [(&str, &[&str]); 1] = [("Contours", &["shc"])];

impl PhotogonApp {
    pub(super) fn load_contours(&mut self, parent: Option<&eframe::Frame>) {
        let Some(path) = self.picker.open_kind(parent, &KINDS) else {
            return;
        };
        let read = std::fs::read(&path).ok().and_then(|b| contours::read(&b));
        let Some(all) = read.filter(|all| !all.is_empty()) else {
            self.status = "There are no contours to read in that file.".into();
            return;
        };
        self.status = format!("{} contour(s) loaded.", all.len());
        for new in all {
            self.settings.contours.retain(|c| c.0 != new.0);
            self.settings.contours.push(new);
        }
        self.settings.contours.sort_by_key(|c| c.0.to_lowercase());
    }

    pub(super) fn save_contours(&mut self, parent: Option<&eframe::Frame>) {
        let Some(path) = self.picker.save(parent, "Contours.shc", &KINDS) else {
            return;
        };
        let bytes = contours::write(&self.settings.contours);
        self.status = match std::fs::write(&path, bytes) {
            Ok(()) => format!("{} contour(s) saved.", self.settings.contours.len()),
            Err(e) => format!("The contours could not be saved: {e}"),
        };
    }
}
