//! Work that is done on a picture as it looks: its pixels are turned into RGB
//! for it, and what it changed is turned back.

use crate::composite::render_look;
use crate::doc::{Document, Layer, LayerId};
use crate::mode::ColorMode;
use crate::tile::{Pixels, tiles_in};

impl Document {
    /// What it says of itself once its pixels are turned into how they look.
    fn say_rgb(&mut self) {
        if !self.is_light() {
            (self.info.mode, self.info.icc) = (ColorMode::Rgb, None);
        }
        self.info.linear = false;
    }

    /// The document drawn into one RGB layer.
    pub(super) fn drawn_rgb(&self) -> Self {
        let mut out = Self::empty(self.width, self.height);
        out.depth = self.depth;
        let mut layer = Layer::raster(out.allocate_id(), "Picture");
        layer.pixels = Pixels::new(out.depth);
        for coord in tiles_in(self.canvas()) {
            let rect = coord.rect();
            layer.pixels.write_rect(rect, &render_look(self, rect));
        }
        out.insert_top(layer);
        out
    }

    /// A copy whose layer `id` is in RGB. The others are left as they are,
    /// for work that does not look at them.
    fn with_rgb_layer(&self, id: LayerId) -> Self {
        let mut out = self.clone();
        out.say_rgb();
        out.paper = self.paper;
        if let Some(layer) = out.layers.get_mut(&id) {
            let mut pixels = Pixels::new(self.depth);
            for coord in layer.pixels.coords() {
                let rect = coord.rect();
                pixels.write_rect(rect, &self.pixels_shown(&layer.pixels, rect));
            }
            layer.pixels = pixels;
        }
        out
    }

    /// A copy to look at in RGB: layer `id` alone, or with `all` what every
    /// layer shows together, on the layer that is returned with it.
    pub fn rgb_copy(&self, id: LayerId, all: bool) -> (Self, LayerId) {
        if all {
            let drawn = self.drawn_rgb();
            let layer = drawn.active.unwrap_or(id);
            return (drawn, layer);
        }
        (self.with_rgb_layer(id), id)
    }

    /// Lets `work` change layer `id` in RGB. `seen` is another picture it
    /// looks at.
    pub fn in_rgb<R>(
        &mut self,
        id: LayerId,
        seen: Option<&Self>,
        work: impl FnOnce(&mut Self, Option<&Self>) -> R,
    ) -> R {
        if self.is_rgb() {
            return work(self, seen);
        }
        let seen = seen.map(Self::drawn_rgb);
        let before = self.with_rgb_layer(id);
        let mut after = before.clone();
        let out = work(&mut after, seen.as_ref());
        self.take_rgb(&before, after);
        out
    }

    /// Takes over what became of an RGB copy.
    fn take_rgb(&mut self, before: &Self, mut after: Self) {
        let new: Vec<Layer> = after
            .layers
            .values()
            .filter(|l| before.layer(l.id).is_none())
            .cloned()
            .collect();
        for mut layer in new {
            layer.pixels = self.adopt(layer.pixels);
            self.layers.insert(layer.id, layer);
        }
        let kept: Vec<LayerId> = before.layers.keys().copied().collect();
        for id in kept {
            let (Some(old), Some(new)) = (before.layer(id), after.layers.remove(&id)) else {
                self.layers.remove(&id);
                continue;
            };
            let (dx, dy) = old.props.offset;
            for coord in new.pixels.changed_tiles(&old.pixels) {
                let rect = coord.rect();
                let (a, b) = (old.pixels.read_rect(rect), new.pixels.read_rect(rect));
                self.write_look(id, rect.translate(dx, dy), &a, &b);
            }
            if let Some(mine) = self.layers.get_mut(&id) {
                (mine.props, mine.mask) = (new.props, new.mask);
            }
        }
        self.root = after.root;
        self.active = after.active;
        self.selection = after.selection;
        self.next_id = after.next_id;
    }
}
