//! A shape's inside and its line apart, for layers clipped to it: they lie
//! over the one and under the other.

use std::sync::{Arc, Mutex, PoisonError};

use super::drawn_shape;
use crate::depth::Depth;
use crate::doc::{Document, ShapeSpec};
use crate::mode::ColorMode;
use crate::tile::Pixels;

/// The inside and the line.
pub type Parts = (Pixels, Pixels);

/// What decides how they look.
#[derive(Clone, PartialEq)]
struct Key {
    spec: ShapeSpec,
    mode: ColorMode,
    icc: Option<Arc<Vec<u8>>>,
    depth: Depth,
    patterns: usize,
}

/// The last few. A picture is put together tile by tile, and each asks.
static MADE: Mutex<Vec<(Key, Parts)>> = Mutex::new(Vec::new());
const KEPT: usize = 8;

/// `None` for a shape that has only one of the two.
pub fn parts(doc: &Document, spec: &ShapeSpec) -> Option<Parts> {
    let line = spec.stroke.filter(|s| s.width > 0.0 && s.color[3] > 0);
    if line.is_none() || (spec.fill.is_none() && spec.paint.is_none()) {
        return None;
    }
    let key = Key {
        spec: spec.clone(),
        mode: doc.info.mode.clone(),
        icc: doc.info.icc.clone(),
        depth: doc.depth,
        patterns: doc.extras.patterns.len(),
    };
    let known = |list: &Vec<(Key, Parts)>| {
        let found = list.iter().find(|m| m.0 == key);
        found.map(|m| m.1.clone())
    };
    let lock = || MADE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(parts) = known(&lock()) {
        return Some(parts);
    }
    let inside = ShapeSpec {
        stroke: None,
        stroke_paint: None,
        ..spec.clone()
    };
    let line = ShapeSpec {
        fill: None,
        paint: None,
        ..spec.clone()
    };
    let parts = (drawn_shape(doc, &inside), drawn_shape(doc, &line));
    let mut made = lock();
    made.truncate(KEPT - 1);
    made.insert(0, (key, parts.clone()));
    Some(parts)
}
