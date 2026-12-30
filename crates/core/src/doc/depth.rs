//! Changing a document's bit depth.

use super::Document;
use crate::depth::Depth;

impl Document {
    /// Stores every layer at `depth`. Going down rounds; going from 32-bit to
    /// an integer depth clamps values above white. Masks, the selection and
    /// colour settings are 8-bit at every depth. False if nothing changed.
    ///
    /// 32-bit pictures hold amounts of light. Only RGB and gray ones have 32
    /// bits.
    pub fn set_depth(&mut self, depth: Depth) -> bool {
        use crate::mode::ColorMode as M;
        let deep = depth == Depth::Float && self.depth != Depth::Float;
        if deep && matches!(self.info.mode, M::Cmyk | M::Lab | M::Multichannel) {
            return false;
        }
        let stray = |s: &super::smart::Source| s.pixels.depth() != depth;
        let changed = self.depth != depth
            || self.layers.values().any(|l| l.pixels.depth() != depth)
            || self.extras.sources.iter().any(stray);
        if deep {
            self.become_light();
        } else if depth != Depth::Float && self.is_light() {
            self.leave_light(depth);
        }
        self.depth = depth;
        for source in &mut self.extras.sources {
            if source.pixels.depth() != depth {
                source.pixels = source.pixels.convert(depth);
            }
        }
        for layer in self.layers.values_mut() {
            if layer.pixels.depth() != depth {
                layer.pixels = layer.pixels.convert(depth);
            }
        }
        changed
    }

    /// Brings layers that are not stored as the document's others into line.
    /// Text and shape renders arrive as 8-bit, new layers with nothing on them
    /// as RGB.
    pub fn match_depth(&mut self) -> bool {
        let store = self.store();
        let stray = |l: &super::Layer| l.pixels.store() != store;
        let ids: Vec<_> = self.layers().filter(|l| stray(l)).map(|l| l.id).collect();
        for &id in &ids {
            let Some(old) = self.layer(id).map(|l| l.pixels.clone()) else {
                continue;
            };
            let new = if old.store().make == store.make && !self.is_light() {
                old.convert(store.depth)
            } else {
                self.adopt(old)
            };
            if let Some(layer) = self.layer_mut(id) {
                layer.pixels = new;
            }
        }
        !ids.is_empty()
    }

    /// Bytes of pixel tiles held by all layers and masks.
    pub fn stored_bytes(&self) -> usize {
        self.layers.values().map(|l| l.stored_bytes()).sum()
    }
}
