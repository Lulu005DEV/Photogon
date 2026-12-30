//! Copying whole layers, with their masks, styles and text, between documents.

use std::collections::HashMap;

use super::clip_refs::Refs;
use super::{Document, Layer, LayerId, LayerKind};

/// Layers lifted out of a document, ready to be pasted into any other.
#[derive(Clone, Debug)]
pub struct LayerClip {
    /// Every layer taken, groups followed by their contents.
    layers: Vec<Layer>,
    /// The layers that were chosen, bottom first. The rest are their children.
    top: Vec<LayerId>,
    /// Patterns and smart object originals the layers use.
    refs: Refs,
    /// Says what the numbers of the pixels mean.
    of: Box<Document>,
}

impl LayerClip {
    /// How many layers were chosen (not counting group contents).
    pub fn len(&self) -> usize {
        self.top.len()
    }

    pub fn is_empty(&self) -> bool {
        self.top.is_empty()
    }
}

impl Document {
    pub fn copy_layers(&self, ids: &[LayerId]) -> Option<LayerClip> {
        let top = self.stacked(ids);
        if top.is_empty() {
            return None;
        }
        let layers: Vec<Layer> = top
            .iter()
            .flat_map(|&id| self.subtree(id))
            .filter_map(|id| self.layer(id).cloned())
            .collect();
        let refs = Refs::of(self, &layers);
        Some(LayerClip {
            layers,
            top,
            refs,
            of: Box::new(self.meaning()),
        })
    }

    /// Adds the clip above the active layer under new ids, keeping links
    /// between the pasted layers but none to layers already here.
    pub fn paste_layers(&mut self, clip: &LayerClip) -> Vec<LayerId> {
        let fresh: HashMap<LayerId, LayerId> = clip
            .layers
            .iter()
            .map(|l| (l.id, self.allocate_id()))
            .collect();
        let mut links: HashMap<u32, u32> = HashMap::new();
        let mut next_link = self.layers().map(|l| l.props.link).max().unwrap_or(0);
        let mut layers = clip.layers.clone();
        clip.refs.bring((self, &clip.of), &mut layers);
        for mut layer in layers {
            layer.id = fresh[&layer.id];
            layer.pixels = self.carried(&clip.of, layer.pixels);
            // A copy of a Background is an ordinary layer.
            layer.props.background = false;
            if let LayerKind::Group { children, .. } = &mut layer.props.kind {
                children.retain_mut(|c| fresh.get(c).map(|n| *c = *n).is_some());
            }
            if layer.props.link != 0 {
                layer.props.link = *links.entry(layer.props.link).or_insert_with(|| {
                    next_link += 1;
                    next_link
                });
            }
            self.layers.insert(layer.id, layer);
        }
        // An artboard goes beside another, not into it.
        let boards = clip.layers.iter().any(|l| l.props.artboard.is_some());
        let (parent, index) = if boards {
            self.above_active()
        } else {
            self.insert_point()
        };
        let placed: Vec<LayerId> = clip
            .top
            .iter()
            .filter_map(|t| fresh.get(t).copied())
            .collect();
        if let Some(list) = self.siblings_mut(parent) {
            for (k, &id) in placed.iter().enumerate() {
                list.insert((index + k).min(list.len()), id);
            }
        }
        self.active = placed.last().copied().or(self.active);
        placed
    }
}
