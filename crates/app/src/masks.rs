//! Which mask painting goes to: the layer's own, or the one of a smart
//! object's filters.

use photogon_core::doc::{MaskStart, invert_mask};
use photogon_core::{LayerId, LayerKind};

use crate::session::Tab;

impl Tab {
    /// The layer whose mask the paint tools are editing, if any. Adjustment
    /// layers and groups have no pixels, so their mask is always the target.
    pub fn mask_target(&self) -> Option<LayerId> {
        let layer = self.doc.active_layer()?;
        if self.filter_mask_target().is_some() {
            return Some(layer.id);
        }
        layer.mask.as_ref()?;
        let only_mask = matches!(
            layer.props.kind,
            LayerKind::Adjustment(_) | LayerKind::Group { .. } | LayerKind::Fill(_)
        );
        (only_mask || self.mask_of == Some(layer.id)).then_some(layer.id)
    }

    /// The smart object whose filters' mask is being edited, if any.
    pub fn filter_mask_target(&self) -> Option<LayerId> {
        let layer = self.doc.active_layer()?;
        layer.filter_mask()?;
        (self.filters_of == Some(layer.id) && self.mask_of == self.filters_of).then_some(layer.id)
    }

    /// Painting now goes to the layer's own mask.
    pub fn paint_mask(&mut self, id: LayerId) {
        (self.mask_of, self.vector_of, self.filters_of) = (Some(id), None, None);
        self.doc.edit_filter_mask(None);
    }

    /// Painting now goes to the mask of the layer's smart filters.
    pub fn paint_filter_mask(&mut self, id: LayerId) {
        (self.mask_of, self.vector_of, self.filters_of) = (Some(id), None, Some(id));
        self.doc.edit_filter_mask(Some(id));
    }

    /// Lets go of the filters' mask when another layer or part of it was
    /// picked, and keeps hold of it after Undo.
    pub fn follow_filter_mask(&mut self) {
        let held = self.filter_mask_target();
        let marked = self.doc.layers().find_map(|l| match &l.props.kind {
            LayerKind::Smart(s) if s.filter_mask.edited => Some(l.id),
            _ => None,
        });
        if held != self.filters_of || held != marked {
            self.filters_of = held;
            self.doc.edit_filter_mask(held);
        }
    }

    /// Adds a mask to the filters of a smart object, from the selection if
    /// there is one, or takes it away.
    pub fn toggle_filter_mask(&mut self, id: LayerId) {
        let has = self
            .doc
            .layer(id)
            .is_some_and(|l| l.filter_mask().is_some());
        let label = if has {
            "Delete Filter Mask"
        } else {
            "Add Filter Mask"
        };
        self.edit(label, |doc| {
            if has {
                return doc.edit_smart(id, |s| s.filter_mask = Default::default());
            }
            doc.add_filter_mask(id, MaskStart::RevealSelection)
                || doc.add_filter_mask(id, MaskStart::RevealAll)
        });
        self.follow_filter_mask();
    }

    /// Image > Adjustments > Invert on the mask that is being edited.
    pub fn invert_edited_mask(&mut self, id: LayerId) {
        self.edit("Invert Mask", |doc| invert_mask(doc, id));
    }
}
