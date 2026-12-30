//! Changing the filters of a smart object, and the mask they share.

use super::mask::inverted;
use super::{Document, LayerId, MaskStart, SmartFilter, SmartSpec, SmartWork};
use crate::tile::Plane;

impl Document {
    /// Gives the filters of a smart object a mask. False if they have one,
    /// or it needs a selection and there is none.
    pub fn add_filter_mask(&mut self, id: LayerId, start: MaskStart) -> bool {
        self.settle_smart(id);
        let chosen = self.selection.clone();
        let plane = match start {
            MaskStart::RevealAll => Some(Plane::new(255)),
            MaskStart::HideAll => Some(Plane::new(0)),
            MaskStart::RevealSelection => chosen,
            MaskStart::HideSelection => chosen.map(|s| inverted(&s)),
        };
        match self.smart_mut(id) {
            Some(spec) if spec.filter_mask.plane.is_none() && plane.is_some() => {
                (spec.filter_mask.plane, spec.filter_mask.off) = (plane, false);
            }
            _ => return false,
        }
        self.refresh_smart(id);
        true
    }

    /// Adds a filter to the end of a smart object's list. The first one gets
    /// a mask: what is selected, which is then no longer selected, or
    /// everything.
    /// Does `work` to a layer: as a smart filter on a smart object, or to the
    /// pixels.
    pub fn apply_work(&mut self, id: LayerId, work: &SmartWork) -> bool {
        if self.is_smart(id) {
            return self.add_smart_filter(id, work.clone());
        }
        match work {
            SmartWork::Adjust(a) => crate::adjust::apply_to_layer(self, id, a),
            SmartWork::Filter(f) => crate::filter::apply_to_layer(self, id, *f),
            SmartWork::Develop(d) => crate::develop::apply_to_layer(self, id, &d.camera_raw),
            SmartWork::Liquify(m) => crate::filter::liquify::apply(self, id, &m.liquify),
            SmartWork::Large(work) => crate::filter::window::apply(self, id, work),
        }
    }

    pub fn add_smart_filter(&mut self, id: LayerId, work: impl Into<SmartWork>) -> bool {
        let Some(spec) = self.smart_mut(id) else {
            return false;
        };
        let first = spec.filters.is_empty() && spec.filter_mask.plane.is_none();
        spec.filters.push(SmartFilter::new(work));
        if !first {
            self.refresh_smart(id);
        } else if self.add_filter_mask(id, MaskStart::RevealSelection) {
            self.selection = None;
        } else {
            self.add_filter_mask(id, MaskStart::RevealAll);
        }
        true
    }

    /// Changes the filter list of a smart layer and draws it again. The last
    /// filter takes the mask with it.
    pub fn edit_smart_filters(
        &mut self,
        id: LayerId,
        change: impl FnOnce(&mut Vec<SmartFilter>),
    ) -> bool {
        self.edit_smart(id, |spec| {
            let any = !spec.filters.is_empty();
            change(&mut spec.filters);
            if any && spec.filters.is_empty() {
                (spec.filter_mask, spec.filters_off) = (Default::default(), false);
            }
        })
    }

    /// Changes anything about a smart layer and draws it again.
    pub fn edit_smart(&mut self, id: LayerId, change: impl FnOnce(&mut SmartSpec)) -> bool {
        let Some(spec) = self.smart_mut(id) else {
            return false;
        };
        change(spec);
        self.refresh_smart(id);
        true
    }
}
