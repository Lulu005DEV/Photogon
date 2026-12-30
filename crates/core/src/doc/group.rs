//! Making and unmaking groups.

use super::{Document, Layer, LayerId, LayerKind};

impl Document {
    /// An empty group just above the active layer.
    pub fn new_group(&mut self) -> LayerId {
        let name = self.unique_name("Group");
        let kind = LayerKind::Group {
            children: Vec::new(),
            expanded: true,
        };
        let group = Layer::new(self.allocate_id(), name, kind);
        self.insert_above_active(group)
    }

    /// Wraps several layers in one new group where the topmost of them was.
    /// They keep their order; a Background stays out. Selects the group.
    pub fn group_layers(&mut self, ids: &[LayerId]) -> Option<LayerId> {
        // Bottom first; a layer inside a chosen group goes along with it.
        let mut order = self.stacked(ids);
        order.retain(|&id| !self.is_background(id));
        let (&top, rest) = order.split_last()?;
        let group = self.group_layer(top)?;
        for (at, &id) in rest.iter().enumerate() {
            if let Some(layer) = self.layer_mut(id) {
                layer.props.clipped = false;
            }
            self.move_layer(id, Some(group), at);
        }
        self.active = Some(group);
        Some(group)
    }

    /// Wraps a layer in a new group at the same place and selects the group.
    pub fn group_layer(&mut self, id: LayerId) -> Option<LayerId> {
        if self.is_background(id) {
            return None;
        }
        let parent = self.parent_of(id);
        let index = self.siblings(parent).iter().position(|&i| i == id)?;
        let name = self.unique_name("Group");
        let kind = LayerKind::Group {
            children: Vec::new(),
            // Closed, as Photoshop leaves a group it just made.
            expanded: false,
        };
        let group = Layer::new(self.allocate_id(), name, kind);
        let group = self.insert_at(group, parent, index + 1);
        // Clipping does not carry into the group.
        if let Some(layer) = self.layer_mut(id) {
            layer.props.clipped = false;
        }
        self.move_layer(id, Some(group), 0);
        Some(group)
    }

    /// Puts a group's contents where the group was and removes the group.
    pub fn ungroup(&mut self, id: LayerId) -> bool {
        let Some(layer) = self.layer(id).filter(|l| l.is_group()) else {
            return false;
        };
        let children = layer.children().to_vec();
        let parent = self.parent_of(id);
        let Some(index) = self.siblings(parent).iter().position(|&i| i == id) else {
            return false;
        };
        for (n, &child) in children.iter().enumerate() {
            self.move_layer(child, parent, index + n);
        }
        self.remove(id);
        if let Some(&top) = children.last() {
            self.active = Some(top);
        }
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn several_layers_go_into_one_group_in_the_same_order() {
        let mut doc = Document::new(8, 8, Some([255; 4]));
        doc.make_bottom_background();
        let add = |doc: &mut Document, name: &str| {
            let layer = Layer::new(doc.allocate_id(), name, LayerKind::Raster);
            doc.insert_top(layer)
        };
        let (a, b, c, d) = (
            add(&mut doc, "a"),
            add(&mut doc, "b"),
            add(&mut doc, "c"),
            add(&mut doc, "d"),
        );
        let bottom = doc.root()[0];
        let group = doc.group_layers(&[c, a, bottom]).unwrap();
        assert_eq!(doc.layer(group).unwrap().children(), [a, c]);
        assert_eq!(doc.root(), [bottom, b, group, d], "where the top one was");
        assert_eq!(doc.active, Some(group));
        // A group and a layer inside it: the layer goes along with the group.
        let outer = doc.group_layers(&[group, a, d]).unwrap();
        assert_eq!(doc.layer(outer).unwrap().children(), [group, d]);
        assert!(doc.group_layers(&[bottom]).is_none());
    }

    #[test]
    fn a_new_group_is_empty_and_above_the_active_layer() {
        let mut doc = Document::new(8, 8, None);
        let below = doc.active;
        let group = doc.new_group();
        assert!(doc.layer(group).unwrap().children().is_empty());
        assert_eq!(doc.root(), [below.unwrap(), group]);
        assert_eq!(doc.active, Some(group));
    }
}
