//! New artboards, artboards from layers, and exporting them.

use super::Command;
use crate::app::PhotogonApp;

impl PhotogonApp {
    pub(super) fn run_artboard_command(&mut self, command: Command) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        if command == Command::ArtboardFromLayers {
            let ids = tab.targets();
            let made = tab.edit("Artboard from Layers", |doc| doc.artboard_from_layers(&ids));
            if let Some(id) = made {
                tab.doc.active = Some(id);
                tab.chosen = vec![id];
            }
            return;
        }
        // A new artboard is as big as the last one, or as the page.
        let (w, h) = tab
            .doc
            .artboards()
            .last()
            .and_then(|&id| tab.doc.layer(id)?.props.artboard)
            .map_or((tab.doc.width, tab.doc.height), |a| (a.w, a.h));
        let id = tab.edit("New Artboard", |doc| doc.new_artboard(w, h));
        tab.doc.active = Some(id);
        tab.chosen = vec![id];
        self.status =
            "Artboard added to the right. Move layers into it in the Layers panel.".into();
    }
}
