//! Putting a smart object somewhere else, bent another way.

use kurbo::{Affine, Point, Vec2};

use super::{Bend, Document, FramePart, LayerId, LayerKind, Matrix, SmartSpec};
use crate::geom::IRect;
use crate::transform::{Deform, Mesh, Quality, carry_masks};

/// Where `map` takes the place `p`.
fn carried(map: &Deform, p: [f64; 2]) -> [f64; 2] {
    match map {
        Deform::Affine(a) => {
            let q = *a * Point::new(p[0], p[1]);
            [q.x, q.y]
        }
        Deform::Mesh(m) => m.carry(p),
    }
}

impl SmartSpec {
    /// What it does to the canvas to go from here to where `to` lies, for an
    /// original of `size`.
    pub fn way_to(&self, to: &Self, size: IRect) -> Option<Deform> {
        let (old, new) = (self.deform(size)?, to.deform(size)?);
        let mesh = match (&old, &new) {
            (Deform::Affine(a), Deform::Affine(b)) => {
                return (a.determinant().abs() > 1e-9).then(|| Deform::Affine(*b * a.inverse()));
            }
            (Deform::Mesh(m), Deform::Affine(_)) => {
                let dst = m.src.iter().map(|&p| carried(&new, p)).collect();
                Mesh::new(m.cols, m.rows, m.dst.clone(), dst)
            }
            (_, Deform::Mesh(m)) => {
                let same = matches!(&old, Deform::Mesh(o) if o.src == m.src);
                let src = match &old {
                    Deform::Mesh(o) if same => o.dst.clone(),
                    _ => m.src.iter().map(|&p| carried(&old, p)).collect(),
                };
                Mesh::new(m.cols, m.rows, src, m.dst.clone())
            }
        };
        mesh.map(Deform::from)
    }
}

impl Document {
    /// How a smart object lies on the canvas, with the move of its layer
    /// worked in.
    pub fn smart_place(&self, id: LayerId) -> Option<(Affine, Option<Bend>)> {
        let layer = self.layer(id)?;
        let LayerKind::Smart(spec) = &layer.props.kind else {
            return None;
        };
        let (dx, dy) = layer.props.offset;
        let by = Vec2::new(f64::from(dx), f64::from(dy));
        let place = Affine::new(spec.transform).then_translate(by);
        Some((place, spec.bend.clone()))
    }

    /// Lays a smart object on the canvas in another way, with its masks, and
    /// draws it again from its original.
    pub fn put_smart(
        &mut self,
        id: LayerId,
        transform: Matrix,
        bend: Option<Bend>,
        part: FramePart,
    ) -> bool {
        self.settle_smart(id);
        let Some(size) = self.source_of(id).map(|s| s.area()) else {
            return false;
        };
        let Some(layer) = self.layer_mut(id) else {
            return false;
        };
        let LayerKind::Smart(spec) = &mut layer.props.kind else {
            return false;
        };
        let mut to = SmartSpec::new(spec.source, transform);
        to.bend = bend;
        if to.deform(size).is_none() {
            return false;
        }
        let masked = layer.mask.is_some()
            || spec
                .filter_mask
                .plane
                .as_ref()
                .is_some_and(|p| p.tile_count() > 0)
            || layer.props.vector_mask.is_some()
            || spec.frame.is_some();
        // A picture moved on its own leaves what is round it where it is.
        let way = if masked && part == FramePart::Both {
            spec.way_to(&to, size)
        } else {
            None
        };
        (spec.transform, spec.bend) = (transform, to.bend);
        if let Some(way) = way {
            carry_masks(layer, &way, Quality::Automatic);
        }
        self.refresh_smart(id);
        true
    }

    /// Reset Transform: the original's own size, upright and unbent, about
    /// the same middle.
    pub fn reset_smart(&mut self, id: LayerId) -> bool {
        let Some((place, bend)) = self.smart_place(id) else {
            return false;
        };
        let Some(size) = self.source_of(id).map(|s| s.area()) else {
            return false;
        };
        let mut spec = SmartSpec::new(0, place.as_coeffs());
        spec.bend = bend;
        spec.reset(size);
        // In a frame only the picture is reset.
        let framed = self.layer(id).is_some_and(|l| l.frame().is_some());
        let part = if framed {
            FramePart::Content
        } else {
            FramePart::Both
        };
        self.put_smart(id, spec.transform, None, part)
    }
}
