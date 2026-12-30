//! Vector masks: a path that hides what lies outside it. It stays a path, so
//! its edge is redrawn sharply whatever happens to the layer. It works
//! together with the layer's pixel mask: both have to let a pixel through.

use serde::{Deserialize, Serialize};
use tiny_skia::FillRule;

use super::mask_soft::{feathered, reach, thinned};
use super::{Document, Layer, LayerId, PenPath};
use crate::geom::IRect;
use crate::select::fill_path_with;
use crate::tile::Plane;
use crate::vector::path_ops::outline;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VectorMask {
    /// In the layer's own coordinates, so it moves with the layer.
    pub path: PenPath,
    /// While there is no path: hide everything instead of showing everything.
    pub hide: bool,
    pub disabled: bool,
    /// 0 to 1: how much the mask hides of what it hides.
    pub density: f32,
    /// How soft its edge is, in pixels.
    pub feather: f32,
}

impl Default for VectorMask {
    fn default() -> Self {
        Self {
            path: PenPath::default(),
            hide: false,
            disabled: false,
            density: 1.0,
            feather: 0.0,
        }
    }
}

impl VectorMask {
    /// Coverage over `local` as Feather and Density shape it.
    pub fn values(&self, local: IRect) -> Vec<u8> {
        let mut out = feathered(local, self.feather, None, |r| self.coverage(r));
        thinned(&mut out, self.density);
        out
    }

    /// Coverage over `local`, in the layer's coordinates.
    pub fn coverage(&self, local: IRect) -> Vec<u8> {
        if self.path.is_empty() {
            return vec![if self.hide { 0 } else { 255 }; local.area()];
        }
        let mut out = vec![0; local.area()];
        // Parts that are combined in no special way leave holes where they
        // overlap, as they always have.
        let rule = if self.path.has_ops() {
            FillRule::Winding
        } else {
            FillRule::EvenOdd
        };
        let Some(outline) = outline(&self.path) else {
            return out;
        };
        let shape = fill_path_with(&outline, local, true, rule);
        let width = shape.rect.w.max(0) as usize;
        for (row, line) in shape.data.chunks(width.max(1)).enumerate() {
            let y = (shape.rect.y - local.y) as usize + row;
            let at = y * local.w as usize + (shape.rect.x - local.x) as usize;
            out[at..at + width].copy_from_slice(line);
        }
        out
    }

    /// What the mask lets through beyond its path.
    fn outside(&self) -> u8 {
        let mut out = [if self.path.is_empty() && !self.hide {
            255
        } else {
            0
        }];
        thinned(&mut out, self.density);
        out[0]
    }

    /// The mask as pixels.
    fn plane(&self) -> Plane<u8> {
        let mut plane = Plane::new(self.outside());
        let points = self.path.subpaths.iter().flat_map(|s| &s.anchors);
        let area = points
            .flat_map(|a| [a.point, a.before, a.after])
            .map(|p| IRect::new(p[0].floor() as i32 - 1, p[1].floor() as i32 - 1, 3, 3))
            .fold(IRect::EMPTY, |all, r| all.union(r));
        if !area.is_empty() && !self.path.is_empty() {
            let area = area.inflate(reach(self.feather));
            plane.write_rect(area, &self.values(area));
        }
        plane
    }
}

/// Two masks as one: both have to let a pixel through.
pub(crate) fn both(old: Option<Plane<u8>>, new: Plane<u8>) -> Plane<u8> {
    let Some(old) = old else {
        return new;
    };
    let times = |a: u8, b: u8| ((u16::from(a) * u16::from(b) + 127) / 255) as u8;
    let mut out = Plane::new(times(old.fill(), new.fill()));
    let region = old.content_bounds().union(new.content_bounds());
    out.update_rect(region, |x, y, _| times(old.get(x, y), new.get(x, y)));
    out
}

impl Layer {
    /// Turns the vector mask into (part of) the pixel mask.
    pub fn bake_vector_mask(&mut self) -> bool {
        let Some(vector) = self.props.vector_mask.take() else {
            return false;
        };
        if !vector.disabled {
            // A pixel mask that is off or thinned out would come back with the
            // path, so it is settled first.
            if self.props.mask_disabled {
                self.mask = None;
            }
            self.props.mask_disabled = false;
            self.mask = Some(both(self.mask.take(), vector.plane()));
        }
        true
    }

    /// Passes the vector mask's points, which are in layer coordinates,
    /// through `map`.
    pub fn map_vector_mask(&mut self, map: kurbo::Affine) {
        if let Some(vector) = &mut self.props.vector_mask {
            vector.path.map(|p| {
                let to = map * kurbo::Point::new(f64::from(p[0]), f64::from(p[1]));
                [to.x as f32, to.y as f32]
            });
        }
    }

    /// The vector mask's path in canvas coordinates.
    pub fn vector_mask_path(&self) -> Option<PenPath> {
        let (dx, dy) = self.props.offset;
        let mut path = self.props.vector_mask.as_ref()?.path.clone();
        path.map(|p| [p[0] + dx as f32, p[1] + dy as f32]);
        path.name = format!("{} Vector Mask", self.props.name);
        Some(path)
    }

    /// Replaces the vector mask's path by one in canvas coordinates.
    pub fn set_vector_mask_path(&mut self, mut path: PenPath) {
        let (dx, dy) = self.props.offset;
        path.map(|p| [p[0] - dx as f32, p[1] - dy as f32]);
        path.name.clear();
        if let Some(mask) = &mut self.props.vector_mask {
            mask.path = path;
        }
    }
}

impl Document {
    /// Layer > Vector Mask > Reveal All, Hide All or Current Path (`path` in
    /// canvas coordinates). False if the layer has a vector mask already.
    pub fn add_vector_mask(&mut self, id: LayerId, hide: bool, path: Option<&PenPath>) -> bool {
        // As for layer masks, the Background becomes "Layer 0" first.
        if self.is_background(id) {
            self.layer_from_background("Layer 0");
        }
        let Some(layer) = self.layer_mut(id).filter(|l| l.props.vector_mask.is_none()) else {
            return false;
        };
        layer.props.vector_mask = Some(Box::new(VectorMask {
            hide,
            ..VectorMask::default()
        }));
        if let Some(path) = path {
            layer.set_vector_mask_path(path.clone());
        }
        true
    }
}
