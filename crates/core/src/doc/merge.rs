//! Merge Down, Flatten and the shared "render these layers" step.

use super::{Document, Layer, LayerId, LayerKind};
use crate::blend::BlendMode;
use crate::composite::render_whole;
use crate::geom::IRect;
use crate::tile::Pixels;
use crate::transform::shift_plane;

impl Document {
    /// A document holding copies of just `ids` (with their contents), used to
    /// composite a subset of layers.
    pub(crate) fn isolate(&self, ids: &[LayerId]) -> Document {
        let mut out = Document::empty(self.width, self.height);
        out.extras.patterns = self.extras.patterns.clone();
        out.extras.light = self.extras.light;
        (out.depth, out.info) = (self.depth, self.info.clone());
        for &id in ids {
            for member in self.subtree(id) {
                if let Some(layer) = self.layer(member) {
                    out.layers.insert(member, layer.clone());
                }
            }
        }
        out.root = ids.to_vec();
        out
    }

    /// Canvas-space area that a layer (or group) can paint into.
    pub fn extent(&self, id: LayerId) -> IRect {
        self.subtree(id)
            .iter()
            .filter_map(|&i| self.layer(i))
            .map(|l| self.own_bounds(l).inflate(l.props.effects.margin()))
            .fold(IRect::EMPTY, |a, b| a.union(b))
    }

    /// The layer directly below `id` in the same container.
    pub fn below(&self, id: LayerId) -> Option<LayerId> {
        let list = self.siblings(self.parent_of(id));
        let index = list.iter().position(|&i| i == id)?;
        index.checked_sub(1).and_then(|i| list.get(i).copied())
    }

    /// Renders `ids` into one new raster layer.
    pub(super) fn rasterised(&mut self, ids: &[LayerId], area: IRect, name: String) -> Layer {
        let isolated = self.isolate(ids);
        let pixels = render_whole(&isolated, area);
        let mut layer = Layer::raster(self.allocate_id(), name);
        layer.pixels = Pixels::new(self.store());
        layer.pixels.write_inks(area, &pixels);
        layer
    }

    /// Combines a layer with the one beneath it. Both must be visible.
    pub fn merge_down(&mut self, id: LayerId) -> Option<LayerId> {
        let below = self.below(id)?;
        let (top, base) = (self.layer(id)?, self.layer(below)?);
        // Nothing can be merged into an adjustment layer.
        let adjustment = matches!(base.props.kind, LayerKind::Adjustment(_));
        if !top.props.visible || !base.props.visible || adjustment {
            return None;
        }
        let (name, mode) = (base.props.name.clone(), base.props.blend);
        let onto_background = base.props.background;
        let area = self.extent(id).union(self.extent(below));
        let mut isolated = self.isolate(&[below, id]);
        if let Some(b) = isolated.layer_mut(below) {
            b.props.blend = BlendMode::Normal;
        }
        let pixels = render_whole(&isolated, area);
        let mut merged = Layer::raster(self.allocate_id(), name);
        merged.pixels = Pixels::new(self.store());
        merged.pixels.write_inks(area, &pixels);
        if mode != BlendMode::PassThrough {
            merged.props.blend = mode;
        }
        merged.props.background = onto_background;
        let parent = self.parent_of(id);
        let index = self.siblings(parent).iter().position(|&i| i == below)?;
        self.remove(id);
        self.remove(below);
        Some(self.insert_at(merged, parent, index))
    }

    /// Replaces every layer with one holding the visible result. Hidden layers
    /// are discarded.
    pub fn flatten_image(&mut self) -> LayerId {
        let roots = self.root.clone();
        let layer = self.rasterised(&roots, self.canvas(), "Background".into());
        for id in roots {
            self.remove(id);
        }
        let id = self.insert_top(layer);
        self.settle_flattened(id);
        id
    }

    /// Moves a layer and everything in it.
    /// Moves a layer and everything inside it, masks included, linked to
    /// their layers or not.
    pub fn shift_layer(&mut self, id: LayerId, dx: i32, dy: i32) {
        for member in self.subtree(id) {
            if let Some(layer) = self.layers.get_mut(&member) {
                let (x, y) = layer.props.offset;
                layer.props.offset = (x + dx, y + dy);
            }
        }
    }

    pub fn translate_layer(&mut self, id: LayerId, dx: i32, dy: i32) {
        for member in self.subtree(id) {
            if let Some(layer) = self.layers.get_mut(&member) {
                let (x, y) = layer.props.offset;
                layer.props.offset = (x + dx, y + dy);
                if let Some(board) = &mut layer.props.artboard {
                    (board.x, board.y) = (board.x + dx, board.y + dy);
                }
                if layer.props.mask_unlinked
                    && let Some(mask) = &layer.mask
                {
                    // The mask stays on the canvas: slide it back in layer terms.
                    layer.mask = Some(shift_plane(mask, -dx, -dy));
                }
            }
        }
    }
}
