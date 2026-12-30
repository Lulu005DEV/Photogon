//! Rewriting colours across a whole document: the base for converting
//! between profiles and between colour modes.

use super::{Document, LayerKind};
use crate::color::{Rgba8, from_f32, to_f32};
use crate::depth::Px;

impl Document {
    /// Rewrites the colour of every stored pixel. `f` gets one tile's pixels
    /// at a time (straight alpha) and changes them in place. Layer masks,
    /// the selection and layers without pixels are untouched.
    pub fn recolor(&mut self, f: impl Fn(&mut [Px])) {
        for layer in self.layers.values_mut() {
            for coord in layer.pixels.coords() {
                let rect = coord.rect();
                let mut block = layer.pixels.read_rect(rect);
                f(&mut block);
                layer.pixels.write_rect(rect, &block);
            }
        }
    }

    /// Rewrites the 8-bit colours kept in settings: text, shapes and layer
    /// effects. Colours in adjustment layers are not reached.
    pub fn recolor_settings(&mut self, f: impl Fn(Rgba8) -> Rgba8) {
        for layer in self.layers.values_mut() {
            let props = &mut layer.props;
            match &mut props.kind {
                LayerKind::Text(spec) => spec.color = f(spec.color),
                LayerKind::Shape(spec) => {
                    spec.fill = spec.fill.map(&f);
                    if let Some(stroke) = &mut spec.stroke {
                        stroke.color = f(stroke.color);
                    }
                }
                LayerKind::Fill(fill) => fill.recolor(&f),
                _ => {}
            }
            props.effects.recolor(&f);
        }
    }
}

/// Applies a pixel-block conversion to one 8-bit colour.
pub fn recolor_8bit(color: Rgba8, f: impl Fn(&mut [Px])) -> Rgba8 {
    let mut one = [to_f32(color)];
    f(&mut one);
    from_f32(one[0])
}
