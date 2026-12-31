//! Merge Selected, Merge Visible, Stamp and New Layer via Copy or Cut.

use super::{Document, Layer, LayerId, LayerKind};
use crate::geom::IRect;
use crate::paint::can_paint;
use crate::select::{self, pixels};
use crate::tile::Pixels;

impl Document {
    fn push_order(&self, ids: &[LayerId], out: &mut Vec<LayerId>) {
        for &id in ids {
            out.push(id);
            if let Some(layer) = self.layer(id) {
                self.push_order(layer.children(), out);
            }
        }
    }

    /// `ids` from the bottom of the stack to the top. Unknown ids, repeats and
    /// anything inside another chosen group are dropped.
    pub fn stacked(&self, ids: &[LayerId]) -> Vec<LayerId> {
        let mut order = Vec::new();
        self.push_order(&self.root, &mut order);
        let known: Vec<LayerId> = ids
            .iter()
            .copied()
            .filter(|&i| self.layer(i).is_some())
            .collect();
        let mut keep: Vec<(usize, LayerId)> = Vec::new();
        for &id in &known {
            let inside = known
                .iter()
                .any(|&g| g != id && self.subtree(g).contains(&id));
            let at = order.iter().position(|&o| o == id);
            if let (false, Some(at)) = (inside, at)
                && keep.iter().all(|k| k.1 != id)
            {
                keep.push((at, id));
            }
        }
        keep.sort_by_key(|k| k.0);
        keep.into_iter().map(|k| k.1).collect()
    }

    /// True if the layer and every group around it are switched on.
    pub fn is_shown(&self, id: LayerId) -> bool {
        let mut next = Some(id);
        while let Some(current) = next {
            if !self.layer(current).is_some_and(|l| l.props.visible) {
                return false;
            }
            next = self.parent_of(current);
        }
        true
    }

    fn shown(&self, ids: &[LayerId]) -> Vec<LayerId> {
        let mut out = self.stacked(ids);
        out.retain(|&id| self.is_shown(id));
        out
    }

    fn joint_extent(&self, ids: &[LayerId]) -> IRect {
        ids.iter()
            .fold(IRect::EMPTY, |a, &id| a.union(self.extent(id)))
    }

    /// Renders the shown layers among `ids` into one layer that replaces them,
    /// at the place of the top-most. Needs at least two.
    pub fn merge_layers(&mut self, ids: &[LayerId]) -> Option<LayerId> {
        let ids = self.shown(ids);
        let top = *ids.last().filter(|_| ids.len() > 1)?;
        let name = self.layer(top)?.props.name.clone();
        let parent = self.parent_of(top);
        let index = self.siblings(parent).iter().position(|&i| i == top)?;
        let area = self.joint_extent(&ids);
        let background = self.background().filter(|b| ids.contains(b));
        let merged = self.rasterised(&ids, area, name);
        let new = self.insert_at(merged, parent, index + 1);
        for &id in &ids {
            self.remove(id);
        }
        // Merged with the Background, the result is the Background.
        if background.is_some() && self.move_layer(new, None, 0) {
            if let Some(layer) = self.layer_mut(new) {
                layer.props.background = true;
                layer.props.name = "Background".into();
            }
            self.fill_background_gaps();
        }
        self.active = Some(new);
        Some(new)
    }

    /// Merges every visible top-level layer. Hidden layers stay as they are.
    pub fn merge_visible(&mut self) -> Option<LayerId> {
        let roots = self.root.clone();
        self.merge_layers(&roots)
    }

    /// Adds a layer holding the combined look of the shown layers among `ids`,
    /// right above the top-most of them, without touching them.
    pub fn stamp_layers(&mut self, ids: &[LayerId]) -> Option<LayerId> {
        let ids = self.shown(ids);
        let area = self.joint_extent(&ids).intersect(self.canvas());
        if ids.is_empty() || area.is_empty() {
            return None;
        }
        let name = self.unique_name("Layer");
        let stamped = self.rasterised(&ids, area, name);
        self.active = ids.last().copied();
        Some(self.insert_above_active(stamped))
    }

    /// The picture as it looks in a new layer above the active one.
    pub fn stamp_visible(&mut self) -> Option<LayerId> {
        let (roots, active) = (self.shown(&self.root.clone()), self.active);
        let area = self.joint_extent(&roots).intersect(self.canvas());
        if roots.is_empty() || area.is_empty() {
            return None;
        }
        let name = self.unique_name("Layer");
        let stamped = self.rasterised(&roots, area, name);
        self.active = active;
        Some(self.insert_above_active(stamped))
    }

    /// New Layer via Copy (or Cut): the selected pixels of `id` go to a new
    /// layer above it. Needs a selection and a pixel layer.
    pub fn layer_via_selection(&mut self, id: LayerId, cut: bool) -> Option<LayerId> {
        let area = select::bounds(self)?;
        let layer = self.layer(id)?;
        if !matches!(layer.props.kind, LayerKind::Raster) || (cut && !can_paint(self, id)) {
            return None;
        }
        let rect = area.intersect(layer.pixel_bounds());
        if rect.is_empty() {
            return None;
        }
        let lifted = pixels::taken(self, id, rect);
        if cut {
            pixels::clear(self, id);
        }
        let mut copy = Layer::raster(self.allocate_id(), self.unique_name("Layer"));
        copy.pixels = Pixels::new(self.store());
        copy.pixels.write_inks(rect, &lifted);
        let parent = self.parent_of(id);
        let index = self.siblings(parent).iter().position(|&i| i == id)?;
        Some(self.insert_at(copy, parent, index + 1))
    }
}
