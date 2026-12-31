//! Layer menu actions. They act on every selected layer.

use egui::Context;
use photogon_core::Layer;

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, DuplicateDialog};

impl PhotogonApp {
    /// Deletes the picked layers, or first asks as the bin does (unless
    /// Panel Options says not to).
    pub fn delete_layers(&mut self, ask: bool) {
        if ask && self.settings.panels.ask_before_bin {
            self.dialog = Some(Dialog::DeleteLayers { ask_again: true });
            return;
        }
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let targets = tab.targets();
        if !tab.doc.can_do_without(&targets) {
            return;
        }
        tab.edit("Delete Layer", |doc| {
            targets.iter().for_each(|&id| {
                doc.remove(id);
            });
        });
    }

    /// Ctrl+click on New Layer: an empty layer below the active one.
    pub fn new_layer_below(&mut self) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        tab.edit("New Layer", |doc| {
            let (parent, above) = doc.insert_point();
            let layer = Layer::raster(doc.allocate_id(), doc.unique_name("Layer"));
            doc.insert_at(layer, parent, above.saturating_sub(1));
        });
    }

    pub(super) fn run_layer_command(&mut self, ctx: &Context, command: Command) {
        use Command as C;
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let targets = tab.targets();
        match command {
            C::NewLayer => {
                tab.edit("New Layer", |doc| {
                    let name = doc.unique_name("Layer");
                    let layer = Layer::raster(doc.allocate_id(), name);
                    doc.insert_above_active(layer);
                });
            }
            C::DuplicateLayer => {
                self.dialog = DuplicateDialog::new(self).map(Dialog::Duplicate);
            }
            C::DeleteLayer => self.delete_layers(false),
            // Merging composites whole layers, so it runs in the background.
            C::MergeDown if targets.len() > 1 => {
                self.edit_job(ctx, "Merge Layers", move |doc| {
                    doc.merge_layers(&targets).is_some()
                });
            }
            C::MergeDown => {
                if let Some(id) = targets.first().copied() {
                    self.edit_job(ctx, "Merge Down", move |doc| doc.merge_down(id).is_some());
                }
            }
            C::Flatten => {
                self.record(photogon_core::automate::Step::Flatten);
                self.edit_job(ctx, "Flatten Image", |doc| {
                    doc.flatten_image();
                    true
                });
            }
            C::RaiseLayer | C::LowerLayer => {
                let up = command == C::RaiseLayer;
                tab.edit("Layer Order", |doc| {
                    // Move the one nearest the destination first so none jump the others.
                    let order: Vec<_> = if up {
                        targets.iter().rev().copied().collect()
                    } else {
                        targets.clone()
                    };
                    order
                        .iter()
                        .fold(false, |moved, &id| doc.raise(id, up) | moved)
                });
            }
            _ => {}
        }
    }
}
