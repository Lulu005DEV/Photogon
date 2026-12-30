//! What is inside a smart object: the layers it was made of, for editing.

use std::sync::Arc;

use super::{Document, Layer, LayerId, LayerKind, SmartSpec};
use crate::geom::IRect;
use crate::transform::crop;

/// The picture to keep inside a smart object, if there is more to it than
/// its pixels.
pub(super) fn worth_keeping(picture: &Document) -> Option<Arc<Document>> {
    let mut layers = picture.layers();
    let plain = match (layers.next(), layers.next()) {
        (None, _) => true,
        (Some(one), None) => {
            let bare = one.mask.is_none() && !one.props.effects.any_enabled();
            matches!(one.props.kind, LayerKind::Raster) && bare || one.is_background()
        }
        _ => false,
    };
    (!plain).then(|| {
        let mut kept = picture.clone();
        kept.selection = None;
        Arc::new(kept)
    })
}

impl Document {
    /// The contents of original `id` as a picture of their own.
    pub fn contents(&self, id: u32) -> Option<Document> {
        let source = self.source(id)?;
        if let Some(inner) = &source.contents {
            return Some((**inner).clone());
        }
        let mut doc = Document::empty(source.w, source.h);
        doc.set_depth(self.depth);
        doc.info = self.info.clone();
        let mut layer = Layer::raster(doc.allocate_id(), "Layer 1");
        layer.pixels = source.pixels.clone();
        let id = doc.insert_top(layer);
        doc.active = Some(id);
        Some(doc)
    }

    /// The layers `ids` (with what is in them) as a picture of their own,
    /// cut to `area`. With `plain`, without blending, masks and effects.
    pub(super) fn picture_of(&self, ids: &[LayerId], area: IRect, plain: bool) -> Document {
        let mut inner = self.clone();
        inner.selection = None;
        inner.extras.comps.clear();
        inner.extras.timeline = Default::default();
        inner.paths.clear();
        for id in self.root().to_vec() {
            if !ids.contains(&id) && !self.subtree(id).iter().any(|i| ids.contains(i)) {
                inner.remove(id);
            }
        }
        for (at, &id) in ids.iter().enumerate() {
            inner.move_layer(id, None, at);
        }
        for id in inner.root().to_vec() {
            if !ids.contains(&id) {
                inner.remove(id);
            }
        }
        if let (true, Some(layer)) = (plain, ids.first().and_then(|&id| inner.layer_mut(id))) {
            let old = &layer.props;
            let mut bare = Layer::new(layer.id, old.name.clone(), old.kind.clone());
            bare.props.offset = old.offset;
            layer.props = bare.props;
            layer.mask = None;
        }
        crop(&mut inner, area, false);
        inner.active = ids.last().copied();
        inner
    }

    /// Makes several layers, or a group, into one smart object that keeps
    /// them inside.
    pub fn convert_all_to_smart(&mut self, ids: &[LayerId]) -> Option<LayerId> {
        let order = self.stacked(ids);
        let (&top, _) = order.split_last()?;
        if let ([only], true) = (&order[..], self.layer(top).is_some_and(|l| !l.is_group())) {
            return self.convert_to_smart(*only).then_some(*only);
        }
        let area = order
            .iter()
            .map(|&id| self.seen_bounds(id))
            .filter(|b| !b.is_empty())
            .reduce(|a, b| a.union(b))
            .unwrap_or_else(|| self.canvas())
            .intersect(self.canvas());
        if area.is_empty() {
            return None;
        }
        let inner = self.picture_of(&order, area, false);
        let name = self.layer(top)?.props.name.clone();
        let pixels = self.pixels_of(&inner);
        let source = self.add_source(&name, inner.width, inner.height, pixels);
        self.keep_contents(source, Some(Arc::new(inner)));
        let at = [1.0, 0.0, 0.0, 1.0, f64::from(area.x), f64::from(area.y)];
        let spec = SmartSpec::new(source, at);
        let kind = LayerKind::Smart(Box::new(spec));
        let layer = Layer::new(self.allocate_id(), name, kind);
        let parent = self.parent_of(top);
        let index = self.siblings(parent).iter().position(|&i| i == top)?;
        let made = self.insert_at(layer, parent, index + 1);
        for id in order {
            self.remove(id);
        }
        self.active = Some(made);
        self.refresh_smart(made);
        Some(made)
    }

    pub(super) fn keep_contents(&mut self, id: u32, inner: Option<Arc<Document>>) {
        if let Some(source) = self.extras.sources.iter_mut().find(|s| s.id == id) {
            source.contents = inner;
        }
    }

    /// Keeps the layers of `picture`, which original `id` was made from.
    pub(crate) fn keep_layers_of(&mut self, id: u32, picture: &Document) {
        self.keep_contents(id, worth_keeping(picture));
    }

    /// The layer `id` alone, without its blending, mask and effects, if it
    /// holds something that pixels would lose.
    pub(super) fn described(&self, id: LayerId, area: IRect) -> Option<Arc<Document>> {
        let layer = self.layer(id)?;
        let live = matches!(
            layer.props.kind,
            LayerKind::Text(_) | LayerKind::Shape(_) | LayerKind::Fill(_)
        );
        live.then(|| Arc::new(self.picture_of(&[id], area, true)))
    }

    /// Puts an edited picture back into original `id`.
    pub fn put_contents(&mut self, id: u32, picture: &Document) -> bool {
        let Some(name) = self.source(id).map(|s| s.name.clone()) else {
            return false;
        };
        self.replace_source(id, picture, &name)
    }
}

/// Equal when they are the very same picture.
pub(super) fn same(a: &Option<Arc<Document>>, b: &Option<Arc<Document>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}
