//! The adjustment presets of the Adjustments panel.

use photogon_core::adjust::{Adjustment, looks};
use photogon_core::doc::{MaskStart, add_mask};
use photogon_core::{Layer, LayerKind, select};

use crate::app::PhotogonApp;

fn name_of(a: &Adjustment) -> &'static str {
    match a {
        Adjustment::BrightnessContrast { .. } => "Brightness/Contrast",
        Adjustment::Levels(_) => "Levels",
        Adjustment::Vibrance { .. } => "Vibrance",
        Adjustment::PhotoFilter { .. } => "Photo Filter",
        Adjustment::BlackWhite { .. } => "Black & White",
        _ => "Adjustment",
    }
}

impl PhotogonApp {
    /// Adds the layers of a ready-made look above the active layer, as one
    /// undo step. Two or more go into a group named after the look.
    pub fn add_look(&mut self, index: usize) {
        let mut all = looks();
        if index >= all.len() {
            return;
        }
        let look = all.swap_remove(index);
        let Some(tab) = self.tab_mut() else {
            return;
        };
        tab.edit("Adjustment Preset", |doc| {
            let mut made = Vec::new();
            for settings in look.layers {
                let name = doc.unique_name(name_of(&settings));
                let kind = LayerKind::Adjustment(Box::new(settings));
                let layer = Layer::new(doc.allocate_id(), name, kind);
                made.push(doc.insert_above_active(layer));
            }
            let top = if made.len() > 1 {
                let group = doc.group_layers(&made);
                if let Some(l) = group.and_then(|id| doc.layer_mut(id)) {
                    l.props.name = look.name.to_owned();
                }
                group
            } else {
                made.first().copied()
            };
            // A selection limits the whole look, as with one adjustment.
            if let Some(id) = top {
                if doc.selection.is_some() && add_mask(doc, id, MaskStart::RevealSelection) {
                    select::deselect(doc);
                } else {
                    add_mask(doc, id, MaskStart::RevealAll);
                }
            }
        });
    }
}
