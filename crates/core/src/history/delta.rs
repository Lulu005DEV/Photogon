//! The difference between two document states.

use super::optional::OptionalDelta;
use super::pixels::PixelsDelta;
use crate::depth::Depth;
use crate::doc::{Channel, DocInfo, Document, Extras, Layer, LayerId, LayerProps, PenPath};
use crate::tile::rest::Round;

enum Change {
    /// Present only after the step.
    Added(Box<Layer>),
    /// Present only before the step.
    Removed(Box<Layer>),
    Edited {
        id: LayerId,
        props: Option<Box<[LayerProps; 2]>>,
        pixels: PixelsDelta,
        mask: OptionalDelta<u8>,
    },
}

/// Pairs are `[before, after]`.
pub(super) struct Delta {
    size: [(u32, u32); 2],
    depth: [Depth; 2],
    info: Option<Box<[DocInfo; 2]>>,
    root: Option<[Vec<LayerId>; 2]>,
    active: [Option<LayerId>; 2],
    layers: Vec<Change>,
    selection: OptionalDelta<u8>,
    paths: Option<[Vec<PenPath>; 2]>,
    /// Whole lists, which share every tile that did not change.
    channels: Option<Box<[Vec<Channel>; 2]>>,
    /// Shared light, patterns and layer comps, kept whole (patterns share
    /// their pixels).
    extras: Option<Box<[Extras; 2]>>,
}

impl Delta {
    /// `None` when nothing but the active layer differs.
    pub fn between(before: &Document, after: &Document) -> Option<Self> {
        let mut layers = Vec::new();
        for old in before.layers() {
            match after.layer(old.id) {
                None => layers.push(Change::Removed(Box::new(old.clone()))),
                Some(new) => layers.extend(edited(old, new)),
            }
        }
        for new in after.layers() {
            if before.layer(new.id).is_none() {
                layers.push(Change::Added(Box::new(new.clone())));
            }
        }
        let size = [(before.width, before.height), (after.width, after.height)];
        let root = (before.root != after.root).then(|| [before.root.clone(), after.root.clone()]);
        let selection = OptionalDelta::between(&before.selection, &after.selection);
        let paths =
            (before.paths != after.paths).then(|| [before.paths.clone(), after.paths.clone()]);
        let channels = (before.channels != after.channels)
            .then(|| Box::new([before.channels.clone(), after.channels.clone()]));
        let depth = [before.depth, after.depth];
        let info = (before.info != after.info)
            .then(|| Box::new([before.info.clone(), after.info.clone()]));
        let extras = (before.extras != after.extras)
            .then(|| Box::new([before.extras.clone(), after.extras.clone()]));
        let unchanged = layers.is_empty()
            && root.is_none()
            && selection.is_same()
            && paths.is_none()
            && info.is_none()
            && channels.is_none()
            && extras.is_none();
        if unchanged && size[0] == size[1] && depth[0] == depth[1] {
            return None;
        }
        Some(Self {
            size,
            depth,
            info,
            root,
            active: [before.active, after.active],
            layers,
            selection,
            paths,
            channels,
            extras,
        })
    }

    /// The one layer whose pixels, and nothing else, this step changed.
    pub fn pixels_only(&self) -> Option<LayerId> {
        let plain = self.size[0] == self.size[1]
            && self.depth[0] == self.depth[1]
            && self.info.is_none()
            && self.root.is_none()
            && self.selection.is_same()
            && self.paths.is_none()
            && self.channels.is_none()
            && self.extras.is_none();
        match self.layers.as_slice() {
            [
                Change::Edited {
                    id,
                    props: None,
                    mask,
                    ..
                },
            ] if plain && mask.is_same() => Some(*id),
            _ => None,
        }
    }

    pub fn apply(&self, doc: &mut Document, forward: bool) {
        let side = usize::from(forward);
        (doc.width, doc.height) = self.size[side];
        doc.depth = self.depth[side];
        if let Some(info) = &self.info {
            doc.info.clone_from(&info[side]);
        }
        if let Some(root) = &self.root {
            doc.root.clone_from(&root[side]);
        }
        for change in &self.layers {
            match change {
                Change::Added(layer) | Change::Removed(layer) => {
                    let exists = forward == matches!(change, Change::Added(_));
                    if exists {
                        doc.layers.insert(layer.id, (**layer).clone());
                    } else {
                        doc.layers.remove(&layer.id);
                    }
                }
                Change::Edited {
                    id,
                    props,
                    pixels,
                    mask,
                } => {
                    if let Some(layer) = doc.layers.get_mut(id) {
                        if let Some(p) = props {
                            layer.props.clone_from(&p[side]);
                        }
                        pixels.apply(&mut layer.pixels, side);
                        mask.apply(&mut layer.mask, side);
                    }
                }
            }
        }
        self.selection.apply(&mut doc.selection, side);
        if let Some(paths) = &self.paths {
            doc.paths.clone_from(&paths[side]);
        }
        if let Some(channels) = &self.channels {
            doc.channels.clone_from(&channels[side]);
        }
        if let Some(extras) = &self.extras {
            doc.extras.clone_from(&extras[side]);
        }
        doc.active = self.active[side];
    }

    /// Sends the tiles of this step to the scratch disk.
    pub fn rest(&mut self, round: &mut Round) {
        self.selection.rest(round);
        for change in &mut self.layers {
            match change {
                Change::Added(l) | Change::Removed(l) => l.rest(round),
                Change::Edited { pixels, mask, .. } => {
                    pixels.rest(round);
                    mask.rest(round);
                }
            }
        }
        let channels = self.channels.iter_mut().flat_map(|c| c.iter_mut());
        channels.flatten().for_each(|c| round.plane(&mut c.plane));
    }

    pub fn stored_tiles(&self) -> usize {
        let selection = self.selection.stored_tiles();
        let layers = self
            .layers
            .iter()
            .map(|c| match c {
                Change::Added(l) | Change::Removed(l) => {
                    l.pixels.tile_count() + l.mask.as_ref().map_or(0, |m| m.tile_count())
                }
                Change::Edited { pixels, mask, .. } => pixels.stored_tiles() + mask.stored_tiles(),
            })
            .sum::<usize>();
        layers + selection
    }
}

fn edited(old: &Layer, new: &Layer) -> Option<Change> {
    let props = (old.props != new.props).then(|| Box::new([old.props.clone(), new.props.clone()]));
    let pixels = PixelsDelta::between(&old.pixels, &new.pixels);
    let mask = OptionalDelta::between(&old.mask, &new.mask);
    let changed = props.is_some() || !pixels.is_empty() || !mask.is_same();
    changed.then_some(Change::Edited {
        id: old.id,
        props,
        pixels,
        mask,
    })
}
