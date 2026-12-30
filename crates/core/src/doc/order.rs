//! Moving several layers at once, sending them to an end of the stack, and
//! showing one layer on its own.

use super::{Document, LayerId};

impl Document {
    /// Moves layers into `parent` at `index` (bottom is 0, counted before the
    /// move). They end up next to each other in the order they had. A layer
    /// inside another moved group goes along with it; the Background stays.
    pub fn move_layers(&mut self, ids: &[LayerId], parent: Option<LayerId>, index: usize) -> bool {
        let mut moving = self.stacked(ids);
        moving.retain(|&id| {
            !self.is_background(id) && parent.is_none_or(|p| !self.subtree(id).contains(&p))
        });
        let floor = usize::from(parent.is_none() && self.background().is_some());
        // The first layer above the gap that stays put marks the place.
        let anchor = self
            .siblings(parent)
            .iter()
            .skip(index.max(floor))
            .copied()
            .find(|id| !moving.contains(id));
        let before = (self.root.clone(), self.siblings(parent).to_vec());
        for id in moving {
            let list = self.siblings(parent);
            let at = anchor
                .and_then(|a| list.iter().position(|&x| x == a))
                .unwrap_or(list.len());
            self.move_layer(id, parent, at);
        }
        before != (self.root.clone(), self.siblings(parent).to_vec())
    }

    /// Bring to Front, or Send to Back: each layer goes to the top or bottom
    /// of the group it is in.
    pub fn to_end(&mut self, ids: &[LayerId], front: bool) -> bool {
        let moving = self.stacked(ids);
        let mut parents: Vec<Option<LayerId>> = Vec::new();
        for &id in &moving {
            let parent = self.parent_of(id);
            if !parents.contains(&parent) {
                parents.push(parent);
            }
        }
        let mut moved = false;
        for parent in parents {
            let here: Vec<LayerId> = moving
                .iter()
                .copied()
                .filter(|&id| self.parent_of(id) == parent)
                .collect();
            let index = if front {
                self.siblings(parent).len()
            } else {
                0
            };
            moved |= self.move_layers(&here, parent, index);
        }
        moved
    }

    /// Layer > Arrange > Reverse: turns the order of the chosen layers round.
    /// The places they take up stay the same.
    pub fn reverse_layers(&mut self, ids: &[LayerId]) -> bool {
        let mut chosen = self.stacked(ids);
        chosen.retain(|&id| !self.is_background(id));
        let Some(parent) = chosen.first().map(|&id| self.parent_of(id)) else {
            return false;
        };
        if chosen.len() < 2 || chosen.iter().any(|&id| self.parent_of(id) != parent) {
            return false;
        }
        let Some(list) = self.siblings_mut(parent) else {
            return false;
        };
        let places: Vec<usize> = (0..list.len())
            .filter(|&i| chosen.contains(&list[i]))
            .collect();
        for (&at, &id) in places.iter().zip(chosen.iter().rev()) {
            list[at] = id;
        }
        true
    }

    /// Alt+click on an eye: hides everything except `id`, what is inside it
    /// and the groups around it. Gives back which layers were visible before.
    pub fn show_only(&mut self, id: LayerId) -> Vec<(LayerId, bool)> {
        let before = self.layers().map(|l| (l.id, l.props.visible)).collect();
        let mut shown = id;
        loop {
            let parent = self.parent_of(shown);
            for other in self.siblings(parent).to_vec() {
                if let Some(layer) = self.layer_mut(other) {
                    layer.props.visible = other == shown;
                }
            }
            match parent {
                Some(p) => shown = p,
                None => return before,
            }
        }
    }

    /// Puts back what `show_only` changed.
    pub fn restore_visibility(&mut self, before: &[(LayerId, bool)]) {
        for &(id, on) in before {
            if let Some(layer) = self.layer_mut(id) {
                layer.props.visible = on;
            }
        }
    }

    /// Clips layer `id` to the one below it, or releases it. Releasing also
    /// releases the clipped layers above it, which shared its base.
    pub fn toggle_clip(&mut self, id: LayerId) -> bool {
        let on = !self.layer(id).is_some_and(|l| l.props.clipped);
        if on {
            let below = self.below(id).is_some();
            return match self.layer_mut(id) {
                Some(layer) if below && !layer.props.background => {
                    layer.props.clipped = true;
                    true
                }
                _ => false,
            };
        }
        let list = self.siblings(self.parent_of(id)).to_vec();
        for other in list.into_iter().skip_while(|&x| x != id) {
            match self.layer_mut(other) {
                Some(layer) if layer.props.clipped => layer.props.clipped = false,
                _ => break,
            }
        }
        true
    }
}
