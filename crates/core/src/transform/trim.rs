//! Trim and Reveal All: changing the canvas to fit what is on it.

use super::crop::crop;
use crate::composite::render_display;
use crate::doc::{Document, LayerKind};
use crate::geom::IRect;

/// What counts as empty space around the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrimBasis {
    /// Fully transparent pixels.
    Transparent,
    /// The colour of the top left pixel.
    TopLeft,
    /// The colour of the bottom right pixel.
    BottomRight,
}

/// Which edges may be trimmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrimSides {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

impl TrimSides {
    pub const ALL: Self = Self {
        top: true,
        bottom: true,
        left: true,
        right: true,
    };
}

/// The canvas rectangle that holds everything but the empty edges, or None
/// if there is nothing to take off (or nothing left).
pub fn trim_rect(doc: &Document, basis: TrimBasis, sides: TrimSides) -> Option<IRect> {
    let canvas = doc.canvas();
    let pixels = render_display(doc, canvas);
    let (w, h) = (canvas.w as usize, canvas.h as usize);
    let empty = match basis {
        TrimBasis::Transparent => None,
        TrimBasis::TopLeft => pixels.first().copied(),
        TrimBasis::BottomRight => pixels.last().copied(),
    };
    let differs = |p: [u8; 4]| match empty {
        None => p[3] != 0,
        Some(c) => p != c,
    };
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (i, &p) in pixels.iter().enumerate() {
        if differs(p) {
            let (x, y) = (i % w, i / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    if x1 == 0 {
        return None;
    }
    let left = if sides.left { x0 } else { 0 };
    let top = if sides.top { y0 } else { 0 };
    let right = if sides.right { x1 } else { w };
    let bottom = if sides.bottom { y1 } else { h };
    let rect = IRect::from_corners(left as i32, top as i32, right as i32, bottom as i32);
    (rect != canvas).then_some(rect)
}

/// Cuts the empty edges off the canvas. Returns whether anything changed.
pub fn trim_image(doc: &mut Document, basis: TrimBasis, sides: TrimSides) -> bool {
    match trim_rect(doc, basis, sides) {
        Some(rect) => crop(doc, rect, true),
        None => false,
    }
}

/// Grows the canvas to show everything that hangs over its edges.
pub fn reveal_all(doc: &mut Document) -> bool {
    let all = doc
        .layers()
        .filter(|l| {
            !matches!(
                l.props.kind,
                LayerKind::Adjustment(_) | LayerKind::Group { .. }
            )
        })
        .fold(doc.canvas(), |all, l| all.union(l.pixel_bounds()));
    crop(doc, all, false)
}
