//! Work on one channel only, as when it is chosen in the Channels panel: the
//! others go back to what they were, and so does how solid every pixel is.

use super::{Document, LayerKind};
use crate::mode::Plate;
use crate::rows::map;

impl Document {
    /// Undoes what happened to the pixels of layers since `before` in every
    /// channel but `kept`. Layers that came or changed their kind stay.
    pub fn keep_channel(&mut self, before: &Self, kept: Plate) {
        let at = kept.place();
        for layer in self.layers.values_mut() {
            let Some(old) = before.layers.get(&layer.id) else {
                continue;
            };
            let raster = |k: &LayerKind| matches!(k, LayerKind::Raster);
            let still = old.props.offset == layer.props.offset
                && old.pixels.store() == layer.pixels.store()
                && raster(&old.props.kind)
                && raster(&layer.props.kind);
            if !still {
                continue;
            }
            for coord in layer.pixels.changed_tiles(&old.pixels) {
                let rect = coord.rect();
                let (was, now) = (old.pixels.read_inks(rect), layer.pixels.read_inks(rect));
                let pairs: Vec<_> = was.into_iter().zip(now).collect();
                let block = map(&pairs, |(was, now)| {
                    let mut p = *was;
                    p[at] = if now[3] > 0.0 { now[at] } else { was[at] };
                    p
                });
                layer.pixels.write_inks(rect, &block);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::geom::IRect;

    #[test]
    fn only_the_chosen_channel_changes() {
        let before = Document::new(8, 8, Some([200, 100, 50, 255]));
        let mut doc = before.clone();
        let rect = IRect::new(2, 2, 3, 3);
        let id = doc.active.unwrap();
        let layer = doc.layer_mut(id).unwrap();
        layer.write_canvas(rect, &[[0.0, 0.0, 0.0, 1.0]; 9]);
        doc.keep_channel(&before, Plate::Rgb(1));
        let layer = doc.layer(id).unwrap();
        assert_eq!(layer.pixel8(3, 3), [200, 0, 50, 255]);
        assert_eq!(layer.pixel8(6, 6), [200, 100, 50, 255]);
    }
}
