//! Fill layers: what they cover and how to turn one into pixels.

use super::{Document, Layer, LayerKind};
use crate::depth::Px;
use crate::geom::IRect;

impl Document {
    /// Where one layer's own pixels are. A fill layer covers the canvas.
    pub(crate) fn own_bounds(&self, layer: &Layer) -> IRect {
        match layer.props.kind {
            LayerKind::Fill(_) => self.canvas(),
            _ => layer.pixel_bounds(),
        }
    }

    /// The layer's own pixels (before its mask) for canvas area `rect`.
    /// They are as they look, in sRGB or the picture's own RGB.
    pub fn own_pixels(&self, layer: &Layer, rect: IRect) -> Vec<Px> {
        match &layer.props.kind {
            LayerKind::Fill(fill) => fill.render(&self.extras.patterns, rect, self.canvas()),
            _ => self.layer_shown(layer, rect),
        }
    }

    /// Turns a text, shape, fill or smart layer into plain pixels. Groups,
    /// adjustment layers and layers that already are pixels are left alone.
    pub fn rasterize(&mut self, id: super::LayerId) -> bool {
        let Some(layer) = self.layer(id) else {
            return false;
        };
        let pixels = match &layer.props.kind {
            LayerKind::Group { .. } | LayerKind::Adjustment(_) | LayerKind::Raster => {
                return false;
            }
            LayerKind::Fill(fill) => Some(self.drawn_fill(fill, (0, 0))),
            LayerKind::Text(_) | LayerKind::Shape(_) | LayerKind::Smart(_) => None,
        };
        let Some(layer) = self.layer_mut(id) else {
            return false;
        };
        if let Some(pixels) = pixels {
            layer.pixels = pixels;
            layer.props.offset = (0, 0);
        }
        layer.props.kind = LayerKind::Raster;
        true
    }
}
