//! What an adjustment or filter window does to a picture.

use photogon_core::adjust::{self, Adjustment};
use photogon_core::doc::SmartWork;
use photogon_core::filter::{self, Filter};
use photogon_core::paint::through_mask;
use photogon_core::{Document, LayerId};

use crate::dialogs::Gallery;

#[derive(Clone)]
pub enum Effect {
    Adjust(Adjustment),
    Filter(Filter),
    /// Several filters applied in order, as in Filter Gallery.
    Stack(Gallery),
}

impl Effect {
    /// Applies to the active layer.
    pub fn apply(&self, doc: &mut Document) -> bool {
        match doc.active {
            Some(id) => self.apply_on(doc, id),
            None => false,
        }
    }

    /// Puts these settings into filter `i` of a smart object.
    pub fn replace(&self, doc: &mut Document, id: LayerId, i: usize) -> bool {
        let work = match self {
            Self::Adjust(a) => SmartWork::from(a.clone()),
            Self::Filter(f) => SmartWork::from(*f),
            Self::Stack(_) => return false,
        };
        doc.edit_smart_filters(id, |list| {
            if let Some(f) = list.get_mut(i) {
                f.work = work;
            }
        })
    }

    /// Applies to the active layer's pixels, or to its mask.
    pub fn apply_masked(&self, doc: &mut Document, on_mask: bool) -> bool {
        match doc.active {
            Some(id) if on_mask => through_mask(doc, id, |scratch, s| self.apply_on(scratch, s)),
            _ => self.apply(doc),
        }
    }

    fn apply_on(&self, doc: &mut Document, id: LayerId) -> bool {
        match self {
            Self::Adjust(a) if doc.is_smart(id) => doc.add_smart_filter(id, a.clone()),
            Self::Adjust(a) => adjust::apply_to_layer(doc, id, a),
            Self::Filter(f) if doc.is_smart(id) => doc.add_smart_filter(id, *f),
            Self::Filter(f) => filter::apply_to_layer(doc, id, *f),
            Self::Stack(g) => g.items.iter().filter(|e| e.on).fold(false, |any, e| {
                Self::Filter(e.filter).apply_on(doc, id) | any
            }),
        }
    }
}
