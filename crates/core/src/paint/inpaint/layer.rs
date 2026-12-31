//! Inpainting a layer: pick the window to search, fill, blend back.

use super::by_model::{Filler, fill_by};
use super::fill;
use super::grid::{Grid, P};
use crate::composite::render;
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::paint::{HealMode, Onto, can_paint, selection_weights};
use crate::tile::Plane;

/// How much of the picture around a hole is looked at for texture: about as
/// much as the hole is big, but at least and at most this, in pixels.
const MIN_AROUND: i32 = 320;
const MOST_AROUND: i32 = 1200;

#[derive(Clone, Copy, Debug)]
pub struct Inpaint<'a> {
    /// Patches are `2 * radius + 1` pixels wide.
    pub radius: usize,
    pub passes: usize,
    /// How far from the hole to look for texture, in pixels.
    pub reach: i32,
    /// Pixels added around the hole, to take a halo with it.
    pub grow: i32,
    pub seed: u32,
    /// Who thinks up what was behind; `None` puts it together from pieces of
    /// the picture.
    pub by: Option<&'a dyn Filler>,
}

impl Inpaint<'_> {
    /// For small blemishes: texture from close by.
    pub const SPOT: Inpaint<'static> = Inpaint {
        radius: 3,
        passes: 3,
        reach: 90,
        grow: 1,
        seed: 11,
        by: None,
    };
    /// The same for a spot this large, which needs more to choose from.
    pub fn spot(bounds: IRect) -> Inpaint<'static> {
        Inpaint {
            reach: Self::SPOT.reach.max(bounds.w.max(bounds.h)),
            ..Self::SPOT
        }
    }

    /// For taking something out: looks over the whole layer.
    pub const REMOVE: Inpaint<'static> = Inpaint {
        radius: 4,
        passes: 4,
        reach: 4000,
        grow: 3,
        seed: 23,
        by: None,
    };
}

/// The part of the canvas to work in: the hole and as much around it as may
/// be searched.
pub(super) fn window(bounds: IRect, canvas: IRect, reach: i32) -> IRect {
    let around = bounds.w.max(bounds.h).clamp(MIN_AROUND, MOST_AROUND);
    bounds.inflate(reach.min(around)).intersect(canvas)
}

pub(super) fn grown(mask: &[bool], w: usize, h: usize, by: i32) -> Vec<bool> {
    let mut out = mask.to_vec();
    for _ in 0..by {
        let src = out.clone();
        for i in (0..w * h).filter(|&i| !src[i]) {
            let (x, y) = (i % w, i / w);
            out[i] = (x > 0 && src[i - 1])
                || (x + 1 < w && src[i + 1])
                || (y > 0 && src[i - w])
                || (y + 1 < h && src[i + w]);
        }
    }
    out
}

pub(super) fn premultiplied(p: P) -> P {
    [p[0] * p[3], p[1] * p[3], p[2] * p[3], p[3]]
}

pub(super) fn straight(p: P) -> P {
    let a = p[3].clamp(0.0, 1.0);
    if a <= 1e-6 {
        return [0.0; 4];
    }
    [p[0] / a, p[1] / a, p[2] / a, a].map(|v| v.clamp(0.0, 1.0))
}

/// Replaces the area under `coverage` (canvas space) with texture matched
/// from the rest of the layer. `opacity` is how much of the result to keep.
pub fn inpaint(
    doc: &mut Document,
    id: LayerId,
    coverage: &Plane<u8>,
    how: &Inpaint,
    opacity: f32,
) -> bool {
    inpaint_onto(doc, id, coverage, how, Onto::plain(opacity))
}

/// As `inpaint`, laid onto the layer the way `onto` says.
pub fn inpaint_onto(
    doc: &mut Document,
    id: LayerId,
    coverage: &Plane<u8>,
    how: &Inpaint,
    onto: Onto,
) -> bool {
    if !doc.is_rgb() {
        return doc.in_rgb(id, onto.seen, |doc, seen| {
            inpaint_onto(doc, id, coverage, how, onto.seeing(seen))
        });
    }
    let canvas = doc.canvas();
    let bounds = coverage.content_bounds().intersect(canvas);
    if bounds.is_empty() || !can_paint(doc, id) {
        return false;
    }
    let win = window(bounds, canvas, how.reach.saturating_add(how.grow));
    let (w, h) = (win.w as usize, win.h as usize);
    let covered = coverage.read_rect(win);
    let weights = selection_weights(doc, win);
    let there = onto.seen.map(|view| render(view, win));
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    let mut pixels = layer.read_canvas(win);
    let hole = grown(
        &covered.iter().map(|&c| c > 0).collect::<Vec<_>>(),
        w,
        h,
        how.grow,
    );
    let known = there.as_ref().unwrap_or(&pixels);
    let grid = || Grid {
        w,
        h,
        px: known.iter().map(|&p| premultiplied(p)).collect(),
        busy: Vec::new(),
        hole: hole.clone(),
        barred: Vec::new(),
    };
    let by_model = how.by.and_then(|f| fill_by(grid(), f));
    let filled = by_model.unwrap_or_else(|| fill(grid(), how.radius, how.passes, how.seed).0);
    // A plain fill on the layer itself may also make it clearer; the other
    // modes only ever lay something over what is there.
    let plain = onto.seen.is_none() && onto.mode == HealMode::default();
    for i in (0..w * h).filter(|&i| filled.hole[i]) {
        let edge = if covered[i] > 0 { covered[i] } else { 255 };
        let amount = onto.amount(edge, weights[i]);
        if !plain {
            pixels[i] = onto.lay(pixels[i], straight(filled.px[i]), amount);
            continue;
        }
        let old = premultiplied(pixels[i]);
        let mixed: P = [0, 1, 2, 3].map(|k| old[k] + (filled.px[i][k] - old[k]) * amount);
        pixels[i] = straight(mixed);
    }
    layer.write_painted(win, &pixels);
    true
}
