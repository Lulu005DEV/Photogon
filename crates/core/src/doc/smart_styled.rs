//! A layer with effects as a smart object: the effects go inside with it, and
//! the smart object starts without any.

use std::sync::Arc;

use super::{Advanced, Document, LayerEffects, LayerId, LayerKind, SmartSpec};
use crate::blend::BlendMode;
use crate::geom::IRect;

impl Document {
    /// Where layers are seen, with what their effects add around them.
    pub(super) fn seen_bounds(&self, id: LayerId) -> IRect {
        let Some(layer) = self.layer(id) else {
            return IRect::EMPTY;
        };
        let own = match &layer.props.kind {
            LayerKind::Group { children, .. } => children
                .iter()
                .map(|&c| self.seen_bounds(c))
                .filter(|b| !b.is_empty())
                .reduce(|a, b| a.union(b))
                .unwrap_or(IRect::EMPTY),
            _ => self.content_bounds(id),
        };
        if own.is_empty() {
            return own;
        }
        own.inflate(layer.props.effects.margin())
    }

    /// Turns a layer into a smart object that holds it with its effects, its
    /// masks and both its opacities, so that the picture stays the same: each
    /// effect has the layer's opacity on its own. The blend mode stays outside.
    pub(super) fn convert_styled(&mut self, id: LayerId) -> bool {
        let area = self.seen_bounds(id);
        let Some(layer) = self.layer(id).filter(|_| !area.is_empty()) else {
            return false;
        };
        let name = layer.props.name.clone();
        let mut alone = self.clone();
        if let Some(inside) = alone.layer_mut(id) {
            let props = &mut inside.props;
            props.blend = BlendMode::Normal;
            (props.clipped, props.visible) = (false, true);
            // Without a picture below there is nothing to look at.
            props.advanced = Advanced {
                blend_if: Default::default(),
                knockout: Default::default(),
                ..props.advanced
            };
        }
        let inner = alone.picture_of(&[id], area, false);
        let pixels = self.pixels_of(&inner);
        let source = self.add_source(&name, inner.width, inner.height, pixels);
        self.keep_contents(source, Some(Arc::new(inner)));
        let Some(layer) = self.layer_mut(id) else {
            return false;
        };
        let at = [1.0, 0.0, 0.0, 1.0, f64::from(area.x), f64::from(area.y)];
        layer.props.kind = LayerKind::Smart(Box::new(SmartSpec::new(source, at)));
        layer.props.offset = (0, 0);
        layer.props.effects = LayerEffects::default();
        (layer.props.opacity, layer.props.advanced.fill) = (1.0, 1.0);
        layer.props.vector_mask = None;
        layer.mask = None;
        self.refresh_smart(id);
        true
    }
}
