//! Convert to Layers: a smart object as the layers it was made of.

use super::{Document, Layer, LayerId, LayerKind, SmartSpec};
use crate::text::FontLibrary;
use crate::transform::{Deform, Quality, transform_layer};

/// A layer whose look is all in its pixels or description, so that it can
/// take over the smart object's blending, mask and style.
fn bare(layer: &Layer) -> bool {
    let plain = Layer::new(layer.id, String::new(), layer.props.kind.clone());
    let (a, b) = (&layer.props, &plain.props);
    layer.mask.is_none()
        && !layer.is_group()
        && !matches!(layer.props.kind, LayerKind::Adjustment(_))
        && (a.opacity, a.blend) == (b.opacity, b.blend)
        && a.vector_mask.is_none()
        && a.effects == b.effects
        && a.advanced == b.advanced
        && a.visible
}

impl Document {
    /// Puts the layers inside a smart object in its place: as a group, or as
    /// one layer if there is no more. They go where the smart object was
    /// placed. True for `lost` if filters had to be left out.
    pub fn smart_to_layers(
        &mut self,
        id: LayerId,
        fonts: &mut FontLibrary,
    ) -> Option<(LayerId, bool)> {
        let layer = self.layer(id)?.clone();
        let LayerKind::Smart(spec) = &layer.props.kind else {
            return None;
        };
        let size = self.source(spec.source)?.area();
        let map = spec
            .deform(size)?
            .shifted_back(layer.props.offset.0, layer.props.offset.1);
        let inner = self.contents(spec.source)?;
        let clip = inner.copy_layers(inner.root())?;
        self.active = Some(id);
        let made = self.paste_layers(&clip);
        for &m in &made {
            transform_layer(self, m, map.clone(), Quality::Automatic, fonts);
        }
        if let [only] = made[..]
            && self.layer(only).is_some_and(bare)
        {
            let lost = self.keep_filters(only, spec);
            self.take_look(only, &layer);
            self.remove(id);
            self.active = Some(only);
            return Some((only, lost));
        }
        let group = self.group_layers(&made)?;
        self.take_look(group, &layer);
        self.remove(id);
        self.active = Some(group);
        Some((group, !spec.filters.is_empty() && !spec.filters_off))
    }

    /// The name, blending, mask and style of `from` on `to`.
    fn take_look(&mut self, to: LayerId, from: &Layer) {
        let Some(layer) = self.layer_mut(to) else {
            return;
        };
        let mut props = from.props.clone();
        props.kind = layer.props.kind.clone();
        let (dx, dy) = props.offset;
        let (x, y) = layer.props.offset;
        props.offset = layer.props.offset;
        if let Some(vector) = &mut props.vector_mask {
            vector.path.map(|p| {
                let by = |v: f32, d: i32| v + d as f32;
                [by(p[0], dx - x), by(p[1], dy - y)]
            });
        }
        layer.mask = from
            .mask
            .as_ref()
            .map(|m| crate::transform::shift_plane(m, dx - x, dy - y));
        layer.props = props;
    }

    /// Works the filters into a layer made of pixels. True if they are lost.
    fn keep_filters(&mut self, id: LayerId, spec: &SmartSpec) -> bool {
        let used: Vec<_> = spec.filters.iter().filter(|f| f.enabled).collect();
        if used.is_empty() || spec.filters_off {
            return false;
        }
        let simple = used
            .iter()
            .all(|f| f.opacity >= 1.0 && f.blend == crate::blend::BlendMode::Normal);
        let pixels = self
            .layer(id)
            .is_some_and(|l| matches!(l.props.kind, LayerKind::Raster));
        if !simple || !pixels || !spec.filter_mask.shows_all() {
            return true;
        }
        for f in used {
            self.apply_work(id, &f.work);
        }
        false
    }

    /// Keeps every linked original in the document. How many there were.
    pub fn embed_all(&mut self) -> usize {
        let linked = self.extras.sources.iter_mut().filter(|s| s.link.is_some());
        linked.map(|s| s.link = None).count()
    }
}

impl Deform {
    /// The same bend for a picture that is then moved by `dx`, `dy`.
    fn shifted_back(self, dx: i32, dy: i32) -> Self {
        match self {
            Self::Affine(a) => {
                Self::Affine(a.then_translate(kurbo::Vec2::new(f64::from(dx), f64::from(dy))))
            }
            Self::Mesh(m) => {
                let mut m = (*m).clone();
                for p in &mut m.dst {
                    *p = [p[0] + f64::from(dx), p[1] + f64::from(dy)];
                }
                m.into()
            }
        }
    }
}
