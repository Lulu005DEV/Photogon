//! Smart objects: a layer that keeps its original pixels, so resizing and
//! filtering can be redone without losing quality.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::frame::PicFrame;
use super::smart_bend::Bend;
use super::smart_filter::{FilterMask, SmartFilter};
use super::smart_link::Link;
use super::{Document, Layer, LayerId, LayerKind, Matrix};
use crate::geom::IRect;
use crate::tile::Pixels;

/// The original of a smart object. Pixel (0, 0) is its top-left corner.
#[derive(Clone, Debug)]
pub struct Source {
    pub id: u32,
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub pixels: Pixels,
    /// The file it is read from again, for a linked smart object.
    pub link: Option<Link>,
    /// The picture with its layers, where there is more to it than `pixels`.
    pub contents: Option<Arc<Document>>,
}

impl Source {
    /// Its pixels, from their own top left.
    pub fn area(&self) -> IRect {
        IRect::new(0, 0, self.w as i32, self.h as i32)
    }
}

/// Equal when they hold the very same tiles, which is all undo needs to know.
impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        (self.id, &self.name, self.w, self.h, &self.link)
            == (other.id, &other.name, other.w, other.h, &other.link)
            && self.pixels.same_as(&other.pixels)
            && super::smart_contents::same(&self.contents, &other.contents)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmartSpec {
    /// Which entry of the document's sources this draws.
    pub source: u32,
    /// Maps the original, bent if it is, to the canvas.
    pub transform: Matrix,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bend: Option<Bend>,
    /// The outline that shows it, if it is in a frame. A frame without a
    /// picture has 0 for its source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<Box<PicFrame>>,
    /// Applied in order, after the transform, to the layer's pixels.
    #[serde(default)]
    pub filters: Vec<SmartFilter>,
    /// The one switch for all the filters.
    #[serde(default)]
    pub filters_off: bool,
    /// Where the filters show. Its pixels are saved beside the layer's.
    #[serde(default)]
    pub filter_mask: FilterMask,
}

impl SmartSpec {
    pub fn new(source: u32, transform: Matrix) -> Self {
        Self {
            source,
            transform,
            bend: None,
            frame: None,
            filters: Vec::new(),
            filters_off: false,
            filter_mask: FilterMask::default(),
        }
    }
}

impl Document {
    pub fn source(&self, id: u32) -> Option<&Source> {
        self.extras.sources.iter().find(|s| s.id == id)
    }

    /// Stores `pixels` (top-left at 0, 0) as a new original and returns its id.
    pub fn add_source(&mut self, name: &str, w: u32, h: u32, pixels: Pixels) -> u32 {
        self.extras.next_source += 1;
        let id = self.extras.next_source;
        let name = name.to_owned();
        self.extras.sources.push(Source {
            id,
            name,
            w,
            h,
            pixels,
            link: None,
            contents: None,
        });
        id
    }

    /// Makes a layer into a smart object that draws the same picture. Text,
    /// shapes and fills stay what they are inside it, and so do effects.
    pub fn convert_to_smart(&mut self, id: LayerId) -> bool {
        // The Background becomes an ordinary layer by it.
        if self.is_background(id) {
            self.layer_from_background("Layer 0");
        }
        let styled = self.layer(id).is_some_and(|l| {
            l.props.effects.any_enabled() && !matches!(l.props.kind, LayerKind::Smart(_))
        });
        if styled {
            return self.convert_styled(id);
        }
        let described = self.layer(id).is_some_and(|l| {
            matches!(l.props.kind, LayerKind::Fill(_))
                || matches!(l.props.kind, LayerKind::Text(_) | LayerKind::Shape(_))
                    && !l.pixel_bounds().is_empty()
        });
        let area = self.layer(id).map_or(IRect::EMPTY, |l| l.pixel_bounds());
        let inner = described.then(|| self.described(id, area)).flatten();
        if described {
            self.rasterize(id);
        }
        let Some(layer) = self.layer(id) else {
            return false;
        };
        let bounds = layer.pixel_bounds();
        if !matches!(layer.props.kind, LayerKind::Raster) || bounds.is_empty() {
            return false;
        }
        let name = layer.props.name.clone();
        let (w, h) = (bounds.w as u32, bounds.h as u32);
        let mut pixels = Pixels::new(self.store());
        pixels.write_inks(
            IRect::new(0, 0, bounds.w, bounds.h),
            &layer.read_whole(bounds),
        );
        let source = self.add_source(&name, w, h, pixels);
        if bounds == area {
            self.keep_contents(source, inner);
        }
        let Some(layer) = self.layer_mut(id) else {
            return false;
        };
        let (x, y) = (f64::from(bounds.x), f64::from(bounds.y));
        let spec = SmartSpec::new(source, [1.0, 0.0, 0.0, 1.0, x, y]);
        layer.props.kind = LayerKind::Smart(Box::new(spec));
        layer.props.offset = (0, 0);
        self.refresh_smart(id);
        true
    }

    /// New Smart Object via Copy: a copy of the smart object above it with an
    /// original of its own, so changing one leaves the other alone.
    pub fn smart_via_copy(&mut self, id: LayerId) -> Option<LayerId> {
        let LayerKind::Smart(spec) = &self.layer(id)?.props.kind else {
            return None;
        };
        let original = self.source(spec.source)?.clone();
        let copy = self.duplicate(id)?;
        let source = self.add_source(&original.name, original.w, original.h, original.pixels);
        self.keep_contents(source, original.contents);
        if let Some(LayerKind::Smart(spec)) = self.layer_mut(copy).map(|l| &mut l.props.kind) {
            spec.source = source;
        }
        Some(copy)
    }

    /// Turns a smart object back into an ordinary layer holding its picture.
    pub fn rasterize_smart(&mut self, id: LayerId) -> bool {
        match self.layer_mut(id) {
            Some(l) if matches!(l.props.kind, LayerKind::Smart(_)) => {
                l.props.kind = LayerKind::Raster;
                true
            }
            _ => false,
        }
    }

    pub fn is_smart(&self, id: LayerId) -> bool {
        self.layer(id)
            .is_some_and(|l| matches!(l.props.kind, LayerKind::Smart(_)))
    }

    /// The smart layers that draw original `source`.
    pub fn smart_users(&self, source: u32) -> Vec<LayerId> {
        let uses = |l: &&Layer| matches!(&l.props.kind, LayerKind::Smart(s) if s.source == source);
        self.layers().filter(uses).map(|l| l.id).collect()
    }

    /// Drops originals no layer draws. Done when saving.
    pub fn unused_sources(&self) -> Vec<u32> {
        let used = |s: &&Source| !self.smart_users(s.id).is_empty();
        let kept: Vec<u32> = self
            .extras
            .sources
            .iter()
            .filter(used)
            .map(|s| s.id)
            .collect();
        let all = self.extras.sources.iter().map(|s| s.id);
        all.filter(|id| !kept.contains(id)).collect()
    }
}
