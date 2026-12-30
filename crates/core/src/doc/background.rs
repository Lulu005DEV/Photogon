//! The Background layer, as in Photoshop: the opaque layer at the bottom of a
//! picture opened from a flat file or made with a colour. It stays at the
//! bottom, keeps no transparency and cannot be moved; Delete, Cut and moved
//! pixels leave `Document::paper` on it. "Layer from Background" turns it into
//! an ordinary layer, "Background from Layer" makes one.

use super::effects::LayerEffects;
use super::{Document, Layer, LayerId, LayerKind, Locks};
use crate::blend::BlendMode;
use crate::composite::render_whole;
use crate::geom::IRect;
use crate::tile::{InkPx, Pixels, tiles_in};

impl Layer {
    pub fn is_background(&self) -> bool {
        self.props.background
    }

    /// The locks that apply: a Background is always locked for transparency
    /// and position, whatever its own lock buttons say.
    pub fn locks(&self) -> Locks {
        let mut locks = self.props.locks;
        if self.props.background {
            locks.transparency = true;
            locks.position = true;
        }
        locks
    }

    /// Whether every pixel of `area` is solid. Read a tile at a time: a
    /// large picture held whole as working pixels is a gigabyte.
    fn is_solid(&self, area: IRect) -> bool {
        tiles_in(area).all(|c| {
            let part = c.rect().intersect(area);
            self.read_canvas(part).iter().all(|p| p[3] >= 1.0)
        })
    }

    /// Lays `area` over the solid colour `under`, a tile at a time.
    fn make_solid(&mut self, area: IRect, under: InkPx) {
        for c in tiles_in(area) {
            let part = c.rect().intersect(area);
            let pixels = self.read_whole(part);
            if pixels.iter().any(|p| p[3] < 1.0) {
                let filled: Vec<InkPx> = pixels.into_iter().map(|p| over(p, under)).collect();
                self.write_whole(part, &filled);
            }
        }
    }
}

/// `p` laid over an opaque `under`.
fn over(p: InkPx, under: InkPx) -> InkPx {
    let a = p[3].clamp(0.0, 1.0);
    let mix = |i: usize| p[i] * a + under[i] * (1.0 - a);
    [mix(0), mix(1), mix(2), 1.0, mix(4)]
}

impl Document {
    /// The Background layer, if the picture has one.
    pub fn background(&self) -> Option<LayerId> {
        let id = *self.root.first()?;
        self.layer(id).filter(|l| l.props.background).map(|_| id)
    }

    /// Whether Free Transform and the move commands may change layer `id`:
    /// not if its position is locked, except that the Background's selected
    /// pixels can be transformed.
    pub fn can_transform(&self, id: LayerId) -> bool {
        self.layer(id).is_some_and(|l| {
            !l.locks().position || (l.props.background && self.selection.is_some())
        })
    }

    /// Whether `id` is the Background layer.
    pub fn is_background(&self, id: LayerId) -> bool {
        self.background() == Some(id)
    }

    /// A picture just opened from a flat file: a single opaque pixel layer
    /// becomes the Background, one with transparency is called "Layer 0".
    pub fn name_opened(&mut self) {
        let canvas = self.canvas();
        let &[id] = &self.root[..] else {
            return;
        };
        let Some(layer) = self.layer_mut(id) else {
            return;
        };
        if !matches!(layer.props.kind, LayerKind::Raster) {
            return;
        }
        let opaque = layer.is_solid(canvas);
        layer.props.background = opaque;
        layer.props.name = if opaque { "Background" } else { "Layer 0" }.into();
    }

    /// Marks the bottom layer as the Background, for a new picture made with
    /// a colour. False if it is not an opaque pixel layer covering the canvas.
    pub fn make_bottom_background(&mut self) -> bool {
        let canvas = self.canvas();
        let Some(&id) = self.root.first() else {
            return false;
        };
        let Some(layer) = self.layer_mut(id) else {
            return false;
        };
        let fits = matches!(layer.props.kind, LayerKind::Raster) && layer.is_solid(canvas);
        if fits {
            layer.props.background = true;
            layer.props.name = "Background".into();
        }
        fits
    }

    /// A PSD's bottom layer is its Background when Photoshop would show it as
    /// one: an opaque pixel layer called "Background" (or with transparency
    /// locked), with no mask, at full opacity in Normal mode.
    pub fn adopt_psd_background(&mut self) {
        let canvas = self.canvas();
        let Some(layer) = self.root.first().copied().and_then(|id| self.layer_mut(id)) else {
            return;
        };
        let p = &layer.props;
        let plain = matches!(p.kind, LayerKind::Raster)
            && layer.mask.is_none()
            && p.opacity >= 1.0
            && p.blend == BlendMode::Normal
            && (p.name == "Background" || p.locks.transparency);
        if plain && layer.is_solid(canvas) {
            layer.props.background = true;
        }
    }

    /// Layer > New > Layer from Background: the Background becomes an
    /// ordinary layer called `name`.
    pub fn layer_from_background(&mut self, name: &str) -> Option<LayerId> {
        let id = self.background()?;
        let layer = self.layer_mut(id)?;
        layer.props.background = false;
        layer.props.name = name.into();
        Some(id)
    }

    /// Layer > New > Background from Layer: the pixel layer `id`, as it looks
    /// (opacity, mask and style included), over the paper colour, becomes the
    /// Background at the bottom of the stack. False if there is one already.
    pub fn background_from_layer(&mut self, id: LayerId) -> bool {
        let raster = self
            .layer(id)
            .is_some_and(|l| matches!(l.props.kind, LayerKind::Raster));
        if self.background().is_some() || !raster || self.parent_of(id).is_some() {
            return false;
        }
        let canvas = self.canvas();
        let paper = self.own().whole(self.paper);
        let look: Vec<InkPx> = render_whole(&self.isolate(&[id]), canvas)
            .into_iter()
            .map(|p| over(p, paper))
            .collect();
        let store = self.store();
        let Some(layer) = self.layer_mut(id) else {
            return false;
        };
        let props = &mut layer.props;
        (props.opacity, props.blend, props.offset) = (1.0, BlendMode::Normal, (0, 0));
        (props.clipped, props.background) = (false, true);
        props.effects = LayerEffects::default();
        props.advanced = Default::default();
        props.name = "Background".into();
        layer.mask = None;
        layer.pixels = Pixels::new(store);
        layer.pixels.write_inks(canvas, &look);
        self.root.retain(|&i| i != id);
        self.root.insert(0, id);
        true
    }

    /// Fills whatever of the canvas the Background does not cover with the
    /// paper colour, after the canvas grows or turns.
    pub fn fill_background_gaps(&mut self) {
        let canvas = self.canvas();
        let paper = self.own().whole(self.paper);
        let Some(layer) = self.background().and_then(|id| self.layer_mut(id)) else {
            return;
        };
        layer.make_solid(canvas, paper);
    }

    /// Flatten Image's result: transparent parts become white, as in
    /// Photoshop, and the layer is the Background.
    pub(super) fn settle_flattened(&mut self, id: LayerId) {
        let canvas = self.canvas();
        let white = self.own().whole([255; 4]);
        let Some(layer) = self.layer_mut(id) else {
            return;
        };
        layer.make_solid(canvas, white);
        layer.props.background = true;
    }
}
