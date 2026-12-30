//! File > Export > Color Lookup Table: the adjustment layers as a `.cube` file.

use photogon_core::adjust::lookup_out;

use crate::app::PhotogonApp;

const KINDS: [(&str, &[&str]); 1] = [("Color table", &["cube"])];
/// Steps for each color; the middle one of the sizes programs offer.
const SIDE: usize = 33;

impl PhotogonApp {
    pub(super) fn save_lookup(&mut self, parent: Option<&eframe::Frame>) {
        let Some(tab) = self.tab() else {
            return;
        };
        let stem = tab.name.rsplit_once('.').map_or(&*tab.name, |n| n.0);
        let Some(made) = lookup_out::cube(&tab.doc, SIDE, stem) else {
            self.status = "There is no adjustment layer to make a table of.".into();
            return;
        };
        let name = format!("{stem}.cube");
        let Some(mut path) = self.picker.save(parent, &name, &KINDS) else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("cube");
        }
        if let Err(e) = std::fs::write(&path, made.text) {
            self.status = format!("The table could not be saved: {e}");
            return;
        }
        self.status = "Color table saved.".into();
        if !made.left_out.is_empty() {
            self.notice(format!(
                "Color table saved without {}: a table holds only what happens to a color \
                 everywhere alike.",
                made.left_out.join(", ")
            ));
        }
    }
}
