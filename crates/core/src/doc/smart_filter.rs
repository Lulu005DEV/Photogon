//! Filters and adjustments that stay editable on a smart object, and the
//! mask that says where they show.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{Layer, LayerKind};
use crate::adjust::Adjustment;
use crate::blend::BlendMode;
use crate::develop::Develop;
use crate::filter::Filter;
use crate::filter::liquify::Mesh;
use crate::filter::window::Large;
use crate::tile::{Pixels, Plane};

fn on() -> bool {
    true
}

fn full() -> f32 {
    1.0
}

/// What a smart filter does: a filter, or an adjustment of the Image menu.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SmartWork {
    Filter(Filter),
    Adjust(Box<Adjustment>),
    Develop(Box<CameraRaw>),
    Liquify(Box<Liquified>),
    /// Those with a window of their own.
    Large(Box<Large>),
}

/// The strokes of Liquify, under a name of their own as well.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Liquified {
    pub liquify: Mesh,
}

impl From<Mesh> for SmartWork {
    fn from(liquify: Mesh) -> Self {
        Self::Liquify(Box::new(Liquified { liquify }))
    }
}

/// The settings of the Camera Raw Filter, under a name of their own in the
/// file, so that nothing else is taken for them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraRaw {
    pub camera_raw: Develop,
}

impl From<Develop> for SmartWork {
    fn from(camera_raw: Develop) -> Self {
        Self::Develop(Box::new(CameraRaw { camera_raw }))
    }
}

impl From<Large> for SmartWork {
    fn from(work: Large) -> Self {
        Self::Large(Box::new(work))
    }
}

impl From<Filter> for SmartWork {
    fn from(f: Filter) -> Self {
        Self::Filter(f)
    }
}

impl From<Adjustment> for SmartWork {
    fn from(a: Adjustment) -> Self {
        Self::Adjust(Box::new(a))
    }
}

/// It can be switched off, removed, softened and set up again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmartFilter {
    #[serde(rename = "filter")]
    pub work: SmartWork,
    #[serde(default = "on")]
    pub enabled: bool,
    #[serde(default = "full")]
    pub opacity: f32,
    #[serde(default)]
    pub blend: BlendMode,
}

impl SmartFilter {
    pub fn new(work: impl Into<SmartWork>) -> Self {
        Self {
            work: work.into(),
            enabled: true,
            opacity: 1.0,
            blend: BlendMode::Normal,
        }
    }

    pub fn filter(&self) -> Option<Filter> {
        match &self.work {
            SmartWork::Filter(f) => Some(*f),
            SmartWork::Adjust(_)
            | SmartWork::Develop(_)
            | SmartWork::Liquify(_)
            | SmartWork::Large(_) => None,
        }
    }
}

/// The picture before and after all the filters, kept while their mask is
/// painted so that they need not run again.
#[derive(Clone, Debug)]
pub(super) struct Kept {
    pub before: Pixels,
    pub after: Pixels,
    /// `after` is from an opened file, by filters that may come out a little
    /// different here, so it is kept until something else changes.
    pub from_file: bool,
}

/// The mask of a smart object's filters.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FilterMask {
    /// In the layer's own coordinates, as its other mask is.
    #[serde(skip)]
    pub plane: Option<Plane<u8>>,
    /// It is there but does nothing.
    #[serde(default)]
    pub off: bool,
    /// Painting on the layer's mask paints on this one. A matter of the
    /// moment, and no step of the history.
    #[serde(skip)]
    pub edited: bool,
    #[serde(skip)]
    pub(super) kept: Option<Arc<Kept>>,
}

impl FilterMask {
    /// Drops what is only kept to draw faster.
    pub(crate) fn forget(&mut self) {
        self.kept = None;
    }
}

impl Layer {
    /// The mask of the layer's smart filters, if it has one.
    pub fn filter_mask(&self) -> Option<&Plane<u8>> {
        match &self.props.kind {
            LayerKind::Smart(s) => s.filter_mask.plane.as_ref(),
            _ => None,
        }
    }

    /// The mask that painting on this layer's mask changes: the one of its
    /// smart filters while that is being edited, otherwise its own.
    pub fn edited_mask(&self) -> Option<&Plane<u8>> {
        let own = self.mask.as_ref();
        match &self.props.kind {
            LayerKind::Smart(s) if s.filter_mask.edited => s.filter_mask.plane.as_ref().or(own),
            _ => own,
        }
    }

    pub fn edited_mask_mut(&mut self) -> Option<&mut Plane<u8>> {
        match &mut self.props.kind {
            LayerKind::Smart(s) if s.filter_mask.edited && s.filter_mask.plane.is_some() => {
                s.filter_mask.plane.as_mut()
            }
            _ => self.mask.as_mut(),
        }
    }
}

impl FilterMask {
    /// There is none, or it hides nothing.
    pub fn shows_all(&self) -> bool {
        let clear = |p: &Plane<u8>| p.fill() == 255 && p.tile_count() == 0;
        self.off || self.plane.as_ref().is_none_or(clear)
    }
}

/// Equal when it hides the same parts.
impl PartialEq for FilterMask {
    fn eq(&self, other: &Self) -> bool {
        let same = match (&self.plane, &other.plane) {
            (None, None) => true,
            (Some(a), Some(b)) => a.same_as(b),
            _ => false,
        };
        same && self.off == other.off
    }
}
