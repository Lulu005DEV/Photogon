//! Layer tree navigation and structural edits.

use super::{Document, Layer, LayerId, LayerKind};
use crate::blend::BlendMode;

/// One line of the layer list, top-most first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: LayerId,
    pub depth: usize,
}

impl Document {
    /// Blend mode of a layer, `Normal` if the id is unknown.
    pub fn blend_of(&self, id: LayerId) -> BlendMode {
        self.layer(id).map_or(BlendMode::Normal, |l| l.props.blend)
    }

    /// The group containing `id`, or `None` for top-level layers.
    pub fn parent_of(&self, id: LayerId) -> Option<LayerId> {
        self.layers
            .values()
            .find(|l| l.children().contains(&id))
            .map(|l| l.id)
    }

    /// Ids in the container `parent`, bottom first.
    pub fn siblings(&self, parent: Option<LayerId>) -> &[LayerId] {
        match parent {
            None => &self.root,
            Some(p) => self.layers.get(&p).map_or(&[], Layer::children),
        }
    }

    pub(crate) fn siblings_mut(&mut self, parent: Option<LayerId>) -> Option<&mut Vec<LayerId>> {
        match parent {
            None => Some(&mut self.root),
            Some(p) => match &mut self.layers.get_mut(&p)?.props.kind {
                LayerKind::Group { children, .. } => Some(children),
                _ => None,
            },
        }
    }

    /// Rows as shown in the layers panel. Collapsed groups hide their content.
    pub fn rows(&self) -> Vec<Row> {
        let mut out = Vec::new();
        self.push_rows(&self.root, 0, &mut out);
        out
    }

    /// Every layer in panel order, ignoring whether groups are folded. Used
    /// when searching, so nothing hides inside a closed group.
    pub fn all_rows(&self) -> Vec<Row> {
        let mut out = Vec::new();
        self.push_all(&self.root, 0, &mut out);
        out
    }

    fn push_all(&self, ids: &[LayerId], depth: usize, out: &mut Vec<Row>) {
        for &id in ids.iter().rev() {
            out.push(Row { id, depth });
            if let Some(layer) = self.layers.get(&id) {
                self.push_all(layer.children(), depth + 1, out);
            }
        }
    }

    fn push_rows(&self, ids: &[LayerId], depth: usize, out: &mut Vec<Row>) {
        for &id in ids.iter().rev() {
            out.push(Row { id, depth });
            if let Some(LayerKind::Group { children, expanded }) =
                self.layers.get(&id).map(|l| &l.props.kind)
                && *expanded
            {
                self.push_rows(children, depth + 1, out);
            }
        }
    }

    /// Folds or unfolds a group, with `every` the groups inside it too.
    pub fn fold(&mut self, id: LayerId, open: bool, every: bool) {
        let inside = if every { self.subtree(id) } else { vec![id] };
        for id in inside {
            if let Some(LayerKind::Group { expanded, .. }) =
                self.layers.get_mut(&id).map(|l| &mut l.props.kind)
            {
                *expanded = open;
            }
        }
    }

    /// The document with `id` and everything above it hidden: what an
    /// adjustment layer works on.
    pub fn only_below(&self, id: LayerId) -> Self {
        let mut doc = self.clone();
        let mut keep = Some(id);
        while let Some(at) = keep {
            let parent = self.parent_of(at);
            let list = self.siblings(parent);
            let from = list.iter().position(|&l| l == at).unwrap_or(0);
            // The groups around the layer stay; only what is in them above it
            // goes, and the layer itself.
            let from = if at == id { from } else { from + 1 };
            for above in &list[from.min(list.len())..] {
                if let Some(layer) = doc.layers.get_mut(above) {
                    layer.props.visible = false;
                }
            }
            keep = parent;
        }
        doc
    }

    /// `id` followed by everything inside it.
    pub fn subtree(&self, id: LayerId) -> Vec<LayerId> {
        let mut out = vec![id];
        let mut i = 0;
        while i < out.len() {
            if let Some(layer) = self.layers.get(&out[i]) {
                out.extend_from_slice(layer.children());
            }
            i += 1;
        }
        out
    }

    /// Adds a layer at the top of the stack and makes it active.
    pub fn insert_top(&mut self, layer: Layer) -> LayerId {
        let index = self.root.len();
        self.insert_at(layer, None, index)
    }

    /// Adds a layer into `parent` at `index` (bottom is 0) and activates it.
    pub fn insert_at(&mut self, layer: Layer, parent: Option<LayerId>, index: usize) -> LayerId {
        let id = layer.id;
        // Nothing goes below the Background.
        let floor = usize::from(parent.is_none() && self.background().is_some());
        let index = index.max(floor);
        self.next_id = self.next_id.max(id.0 + 1);
        self.layers.insert(id, layer);
        match self.siblings_mut(parent) {
            Some(list) => list.insert(index.min(list.len()), id),
            None => self.root.push(id),
        }
        self.active = Some(id);
        id
    }

    /// Where a new layer goes: just above the active one, in the same group,
    /// or on top of what is on the active artboard.
    pub fn insert_point(&self) -> (Option<LayerId>, usize) {
        match self.active {
            Some(id) if self.artboard(id).is_some() => (Some(id), self.siblings(Some(id)).len()),
            _ => self.above_active(),
        }
    }

    /// Just above the active layer or artboard.
    pub(super) fn above_active(&self) -> (Option<LayerId>, usize) {
        let Some(active) = self.active else {
            return (None, self.root.len());
        };
        let parent = self.parent_of(active);
        let list = self.siblings(parent);
        let index = list.iter().position(|&i| i == active);
        (parent, index.map_or(list.len(), |i| i + 1))
    }

    pub fn insert_above_active(&mut self, layer: Layer) -> LayerId {
        let (parent, index) = self.insert_point();
        self.open(parent);
        self.insert_at(layer, parent, index)
    }

    /// Whether anything is left when `ids` are deleted with all that is in
    /// them. A picture keeps one layer.
    pub fn can_do_without(&self, ids: &[LayerId]) -> bool {
        let gone = |id: &LayerId| ids.iter().any(|&i| self.subtree(i).contains(id));
        !ids.is_empty() && !self.layers.keys().all(gone)
    }

    /// Opens a group in the layer list, so that what goes in can be seen.
    pub(super) fn open(&mut self, group: Option<LayerId>) {
        let layer = group.and_then(|g| self.layer_mut(g));
        if let Some(LayerKind::Group { expanded, .. }) = layer.map(|l| &mut l.props.kind) {
            *expanded = true;
        }
    }
}
