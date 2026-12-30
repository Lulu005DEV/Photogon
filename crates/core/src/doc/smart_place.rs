//! Placing a picture as a smart object.

use super::smart_contents::worth_keeping;
use super::{Document, Layer, LayerId, LayerKind, SmartSpec};
use crate::tile::Pixels;

impl Document {
    /// Adds `picture`, flattened, as a smart object above the active layer:
    /// in the middle of the canvas, made smaller if it is larger than that.
    pub fn place_smart(&mut self, picture: &Document, name: &str) -> LayerId {
        let pixels = self.pixels_of(picture);
        let source = self.add_source(name, picture.width, picture.height, pixels);
        self.keep_contents(source, worth_keeping(picture));
        let (w, h) = (f64::from(picture.width), f64::from(picture.height));
        let (cw, ch) = (f64::from(self.width), f64::from(self.height));
        let scale = (cw / w).min(ch / h).min(1.0);
        // Whole pixels, so that a picture at its own size stays sharp.
        let (x, y) = (
            ((cw - w * scale) / 2.0).floor(),
            ((ch - h * scale) / 2.0).floor(),
        );
        let spec = SmartSpec::new(source, [scale, 0.0, 0.0, scale, x, y]);
        let kind = LayerKind::Smart(Box::new(spec));
        let layer = Layer::new(self.allocate_id(), name, kind);
        let id = self.insert_above_active(layer);
        self.refresh_smart(id);
        id
    }

    /// A picture's flattened pixels in this document's colors and depth.
    pub(crate) fn pixels_of(&self, picture: &Document) -> Pixels {
        self.drawn_from(picture, picture.canvas())
    }

    /// Puts another picture into original `id`. The layers that draw it keep
    /// their middle, scale and filters.
    pub fn replace_source(&mut self, id: u32, picture: &Document, name: &str) -> bool {
        let pixels = self.pixels_of(picture);
        let Some(source) = self.extras.sources.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        let old = source.area();
        (source.w, source.h) = (picture.width, picture.height);
        source.pixels = pixels;
        source.contents = worth_keeping(picture);
        name.clone_into(&mut source.name);
        let new = source.area();
        for layer in self.smart_users(id) {
            if let Some(LayerKind::Smart(spec)) = self.layer_mut(layer).map(|l| &mut l.props.kind) {
                spec.resized(old, new);
            }
            self.refresh_smart(layer);
        }
        true
    }
}
