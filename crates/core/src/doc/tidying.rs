//! What File > Scripts and Layer > Delete do to a whole picture: hidden and
//! empty layers go, styles and masks become pixels.

use crate::doc::{Document, Layer, LayerId, LayerKind, apply_mask};

impl Document {
    fn remove_where(&mut self, gone: impl Fn(&Self, LayerId) -> bool) -> usize {
        let mut count = 0;
        // A group may be empty only once what was in it has gone.
        loop {
            let ids: Vec<LayerId> = self.layers().map(|l| l.id).collect();
            let next = ids.into_iter().find(|&id| {
                self.layer_count() > self.subtree(id).len() && self.may_go(id) && gone(self, id)
            });
            let Some(id) = next else {
                return count;
            };
            count += self.subtree(id).len();
            self.remove(id);
        }
    }

    fn may_go(&self, id: LayerId) -> bool {
        self.layer(id).is_some_and(|l| !l.locks().position)
    }

    /// Removes every hidden layer, and hidden groups with all that is in
    /// them. One layer always stays.
    pub fn remove_hidden(&mut self) -> usize {
        self.remove_where(|doc, id| doc.layer(id).is_some_and(|l| !l.props.visible))
    }

    /// Removes pixel layers without a pixel and groups without a layer.
    pub fn remove_empty(&mut self) -> usize {
        self.remove_where(|doc, id| {
            doc.layer(id).is_some_and(|l| match &l.props.kind {
                LayerKind::Raster => l.pixel_bounds().is_empty(),
                LayerKind::Group { children, .. } => children.is_empty(),
                _ => false,
            })
        })
    }

    /// Makes the style of every layer part of its pixels.
    pub fn flatten_styles(&mut self) -> usize {
        let ids: Vec<LayerId> = self.layers().map(|l| l.id).collect();
        ids.into_iter()
            .filter(|&id| self.rasterize_style(id))
            .count()
    }

    /// Makes the masks of every pixel layer, text, shape and smart object part
    /// of the pixels.
    pub fn flatten_masks(&mut self) -> usize {
        let masked = |l: &Layer| {
            let has = l.mask.is_some() || l.props.vector_mask.is_some();
            let own = !matches!(
                l.props.kind,
                LayerKind::Group { .. } | LayerKind::Adjustment(_) | LayerKind::Fill(_)
            );
            (has && own).then_some(l.id)
        };
        let ids: Vec<LayerId> = self.layers().filter_map(masked).collect();
        let mut count = 0;
        for id in ids {
            self.rasterize(id);
            if let Some(l) = self.layer_mut(id) {
                l.bake_vector_mask();
            }
            count += usize::from(apply_mask(self, id));
        }
        count
    }

    /// Turns every text, shape, fill and smart layer into pixels.
    pub fn rasterize_all(&mut self) -> usize {
        let ids: Vec<LayerId> = self.layers().map(|l| l.id).collect();
        ids.into_iter().filter(|&id| self.rasterize(id)).count()
    }
}

#[cfg(test)]
#[path = "tidying_tests.rs"]
mod tests;
