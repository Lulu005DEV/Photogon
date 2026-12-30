//! Reselect, layers made from a selection, merging and stamping.

use egui::Context;
use photogon_core::select::{self, pixels};

use super::Command;
use crate::app::PhotogonApp;

impl PhotogonApp {
    /// The selected pixels as a new layer, which drops the selection. Without
    /// a selection Copy duplicates the layers.
    fn layer_via(&mut self, cut: bool) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        if tab.doc.selection.is_none() {
            let targets = tab.targets();
            let made = tab.edit("Layer Via Copy", |doc| {
                let mut made = Vec::new();
                for &id in &targets {
                    let name = doc.is_background(id).then(|| doc.unique_name("Layer"));
                    let copy = doc.duplicate(id);
                    // A copied Background is just another layer.
                    if let (Some(name), Some(l)) = (name, copy.and_then(|c| doc.layer_mut(c))) {
                        l.props.name = name;
                    }
                    made.extend(copy);
                }
                made
            });
            tab.doc.active = made.last().copied().or(tab.doc.active);
            tab.chosen = made;
            return;
        }
        let Some(id) = tab.doc.active else {
            return;
        };
        let label = if cut {
            "Layer Via Cut"
        } else {
            "Layer Via Copy"
        };
        // Text, shapes and the like give their pixels too, but only a copy.
        let clip = (!cut).then(|| pixels::copy(&tab.doc)).flatten();
        let made = tab.edit(label, |doc| {
            let made = doc.layer_via_selection(id, cut).is_some()
                || clip.is_some_and(|clip| {
                    pixels::paste(doc, &clip, "Layer");
                    true
                });
            if made {
                select::deselect(doc);
            }
            made
        });
        if !made {
            self.status = if cut {
                "Select pixels on a visible, unlocked pixel layer first.".into()
            } else {
                "There are no pixels to copy here.".into()
            };
        }
    }

    pub(super) fn run_stack_command(&mut self, ctx: &Context, command: Command) {
        use Command as C;
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let targets = tab.targets();
        match command {
            C::Reselect => {
                if let Some(old) = tab.last_selection.clone() {
                    tab.edit("Reselect", |doc| doc.selection = Some(old));
                }
            }
            C::LayerViaCopy | C::LayerViaCut => self.layer_via(command == C::LayerViaCut),
            C::MergeSelected => {
                self.edit_job(ctx, "Merge Layers", move |doc| {
                    doc.merge_layers(&targets).is_some()
                });
            }
            C::MergeVisible => {
                self.edit_job(ctx, "Merge Visible", |doc| doc.merge_visible().is_some());
            }
            C::StampVisible => {
                self.edit_job(ctx, "Stamp Visible", |doc| doc.stamp_visible().is_some());
            }
            C::StampSelected => {
                self.edit_job(ctx, "Stamp Layers", move |doc| {
                    doc.stamp_layers(&targets).is_some()
                });
            }
            _ => {}
        }
    }
}

/// Availability of the commands above.
pub(super) fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    let Some(tab) = app.tab() else {
        return false;
    };
    let doc = &tab.doc;
    let shown_roots = doc.root().iter().filter(|&&id| doc.is_shown(id)).count();
    match command {
        C::Reselect => doc.selection.is_none() && tab.last_selection.is_some(),
        C::LayerViaCopy => doc.active.is_some(),
        C::LayerViaCut => {
            doc.selection.is_some()
                && doc.active_layer().is_some_and(|l| {
                    matches!(l.props.kind, photogon_core::LayerKind::Raster) && l.props.visible
                })
        }
        C::MergeSelected => tab.targets().iter().filter(|&&id| doc.is_shown(id)).count() > 1,
        C::MergeVisible => shown_roots > 1,
        C::StampVisible => shown_roots > 0,
        _ => tab.targets().iter().any(|&id| doc.is_shown(id)),
    }
}
