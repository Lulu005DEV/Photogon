//! Layer commands: delete, duplicate and reorder.

use super::{Document, Layer, LayerId, LayerKind};

impl Document {
    /// A default name such as "Layer 3" that is not in use.
    pub fn unique_name(&self, prefix: &str) -> String {
        (1..)
            .map(|n| format!("{prefix} {n}"))
            .find(|name| self.layers.values().all(|l| l.props.name != *name))
            .unwrap_or_else(|| prefix.to_owned())
    }

    /// Removes a layer and, for groups, its contents. The neighbouring layer
    /// becomes active.
    pub fn remove(&mut self, id: LayerId) -> bool {
        if !self.layers.contains_key(&id) {
            return false;
        }
        let parent = self.parent_of(id);
        let gone = self.subtree(id);
        let position = self.siblings(parent).iter().position(|&i| i == id);
        if let Some(list) = self.siblings_mut(parent) {
            list.retain(|&i| i != id);
        }
        for g in &gone {
            self.layers.remove(g);
        }
        if self.active.is_some_and(|a| gone.contains(&a)) {
            let list = self.siblings(parent);
            let near = position.and_then(|p| list.get(p.saturating_sub(1)).copied());
            self.active = near.or_else(|| list.last().copied()).or(parent);
        }
        true
    }

    /// Copies a layer (deeply for groups) and places the copy above it.
    pub fn duplicate(&mut self, id: LayerId) -> Option<LayerId> {
        let parent = self.parent_of(id);
        let index = self.siblings(parent).iter().position(|&i| i == id)?;
        let mut copy = self.deep_copy(id)?;
        copy.props.name = format!("{} copy", copy.props.name);
        // A copy of the Background is an ordinary layer above it.
        copy.props.background = false;
        Some(self.insert_at(copy, parent, index + 1))
    }

    fn deep_copy(&mut self, id: LayerId) -> Option<Layer> {
        let mut copy = self.layers.get(&id)?.clone();
        copy.id = self.allocate_id();
        if let LayerKind::Group { children, .. } = &mut copy.props.kind {
            let originals = std::mem::take(children);
            for child in originals {
                if let Some(layer) = self.deep_copy(child) {
                    children.push(layer.id);
                    self.layers.insert(layer.id, layer);
                }
            }
        }
        Some(copy)
    }

    /// Moves `id` into `parent` at `index`. Refuses to put a group inside itself
    /// or to move the Background; nothing goes below the Background.
    pub fn move_layer(&mut self, id: LayerId, parent: Option<LayerId>, index: usize) -> bool {
        if self.is_background(id) || parent.is_some_and(|p| self.subtree(id).contains(&p)) {
            return false;
        }
        if parent.is_some_and(|p| !self.layers.get(&p).is_some_and(Layer::is_group)) {
            return false;
        }
        let old_parent = self.parent_of(id);
        let Some(old_index) = self.siblings(old_parent).iter().position(|&i| i == id) else {
            return false;
        };
        if let Some(list) = self.siblings_mut(old_parent) {
            list.remove(old_index);
        }
        let mut index = index;
        if old_parent == parent && old_index < index {
            index -= 1;
        }
        if parent.is_none() && self.background().is_some() {
            index = index.max(1);
        }
        if let Some(list) = self.siblings_mut(parent) {
            list.insert(index.min(list.len()), id);
        }
        true
    }

    /// Moves a layer one step up (`true`) or down. At the end of a group it
    /// steps out of the group.
    pub fn raise(&mut self, id: LayerId, up: bool) -> bool {
        let parent = self.parent_of(id);
        let list = self.siblings(parent);
        let Some(i) = list.iter().position(|&x| x == id) else {
            return false;
        };
        if up && i + 1 < list.len() {
            self.move_layer(id, parent, i + 2)
        } else if !up && i > 0 {
            self.move_layer(id, parent, i - 1)
        } else {
            let Some(group) = parent else {
                return false;
            };
            let around = self.parent_of(group);
            let at = self.siblings(around).iter().position(|&x| x == group);
            at.is_some_and(|at| self.move_layer(id, around, if up { at + 1 } else { at }))
        }
    }
}
