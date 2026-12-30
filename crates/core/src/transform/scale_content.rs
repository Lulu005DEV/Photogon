//! Content-Aware Scale on a layer, or on its selected part.

use kurbo::Affine;

use super::layer::transform_selection;
use super::planes::{transform_mask, transform_pixels};
use super::resample::Quality;
use super::seam::seam_resize;
use crate::depth::Px;
use crate::doc::{ChannelId, Document, LayerId, LayerKind};
use crate::geom::IRect;
use crate::paint::blend_pixel;
use crate::select::pixels;
use crate::tile::Pixels;

/// How the picture is carved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carving {
    /// How much of the change is made by carving, 0 to 1; the rest is plain
    /// scaling.
    pub amount: f64,
    /// The channel whose white parts are spared.
    pub protect: Option<ChannelId>,
    /// Colors of skin are spared.
    pub skin: bool,
}

impl Default for Carving {
    fn default() -> Self {
        Self {
            amount: 1.0,
            protect: None,
            skin: false,
        }
    }
}

/// Whether a color is one that skin of any shade mostly has: a small field of
/// the two color differences (Chai and Ngan, "Face Segmentation Using
/// Skin-Color Map in Videophone Applications", 1999).
fn is_skin(p: &Px) -> bool {
    let [r, g, b] = [p[0], p[1], p[2]].map(|v| v.clamp(0.0, 1.0) * 255.0);
    let cb = 128.0 - 0.168_736 * r - 0.331_264 * g + 0.5 * b;
    let cr = 128.0 + 0.5 * r - 0.418_688 * g - 0.081_312 * b;
    p[3] > 0.5 && (77.0..=127.0).contains(&cb) && (133.0..=173.0).contains(&cr)
}

fn onto(from: IRect, to: IRect) -> Affine {
    Affine::translate((f64::from(to.x), f64::from(to.y)))
        * Affine::scale_non_uniform(
            f64::from(to.w) / f64::from(from.w),
            f64::from(to.h) / f64::from(from.h),
        )
        * Affine::translate((-f64::from(from.x), -f64::from(from.y)))
}

/// The side a preview is worked out at.
const QUICK: i32 = 320;

/// The pixels of `from` at the size of `to`.
fn carved(data: &[Px], from: IRect, to: IRect, keep: &[bool], amount: f64) -> Option<Vec<Px>> {
    let part = |a: i32, b: i32| {
        let v = f64::from(a) + (f64::from(b) - f64::from(a)) * amount.clamp(0.0, 1.0);
        (v.round() as i32).max(2)
    };
    let mid = IRect::new(0, 0, part(from.w, to.w), part(from.h, to.h));
    let out = seam_resize(
        data,
        from.w as usize,
        from.h as usize,
        Some(keep),
        mid.w as usize,
        mid.h as usize,
    )?;
    if (mid.w, mid.h) == (to.w, to.h) {
        return Some(out);
    }
    Some(stretched(&out, mid, IRect::new(0, 0, to.w, to.h)))
}

/// The pixels of `from` stretched plainly to fill `to`.
fn stretched(data: &[Px], from: IRect, to: IRect) -> Vec<Px> {
    let (rect, px) = transform_pixels(data, from, onto(from, to), Quality::Automatic);
    if rect == to {
        return px;
    }
    let mut plane = Pixels::new(crate::depth::Depth::Float);
    plane.write_rect(rect, &px);
    plane.read_rect(to)
}

/// Scales the pixels of a raster layer so that `from` becomes `to`, carving
/// away or doubling the least interesting seams. With a selection only the
/// selected pixels are scaled. `quick` works on a small copy, for a preview.
pub fn scale_content(
    doc: &mut Document,
    id: LayerId,
    to: IRect,
    how: &Carving,
    quick: bool,
) -> bool {
    let raster = doc
        .layer(id)
        .is_some_and(|l| matches!(l.props.kind, LayerKind::Raster));
    if !raster || to.w < 2 || to.h < 2 {
        return false;
    }
    if !doc.is_rgb() {
        // Which seams go is judged by eye.
        return doc.in_rgb(id, None, |doc, _| scale_content(doc, id, to, how, quick));
    }
    if doc.is_background(id) && doc.selection.is_none() {
        doc.layer_from_background("Layer 0");
    }
    doc.active = Some(id);
    let some = doc.selection.is_some();
    let Some(clip) = pixels::copy(doc) else {
        return false;
    };
    let from = clip.rect;
    if from.w < 2 || from.h < 2 {
        return false;
    }
    let channel = how.protect.and_then(|c| doc.channel(c));
    let spared = channel.map(|c| c.plane.read_rect(from));
    let keep =
        |i: usize, p: &Px| spared.as_ref().is_some_and(|s| s[i] > 127) || how.skin && is_skin(p);
    let keep: Vec<bool> = clip
        .data
        .iter()
        .enumerate()
        .map(|(i, p)| keep(i, p))
        .collect();
    let long = from.w.max(from.h).max(to.w).max(to.h);
    let made = if quick && long > QUICK {
        let by = f64::from(QUICK) / f64::from(long);
        let small = |r: IRect| {
            let side = |v: i32| ((f64::from(v) * by).round() as i32).max(2);
            IRect::new(0, 0, side(r.w), side(r.h))
        };
        let (a, b) = (small(from), small(to));
        let data = stretched(&clip.data, from, a);
        let spot = |i: i32| {
            let (x, y) = (i % a.w * from.w / a.w, i / a.w * from.h / a.h);
            keep[(y * from.w + x) as usize]
        };
        let keep: Vec<bool> = (0..a.w * a.h).map(spot).collect();
        carved(&data, a, b, &keep, how.amount).map(|px| stretched(&px, b, to))
    } else {
        carved(&clip.data, from, to, &keep, how.amount)
    };
    let Some(made) = made else {
        return false;
    };
    if some && !pixels::clear(doc, id) {
        return false;
    }
    let map = onto(from, to);
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    if some {
        let mut under = layer.read_canvas(to);
        for (dst, src) in under.iter_mut().zip(made) {
            *dst = blend_pixel(*dst, src, 1.0);
        }
        layer.write_canvas(to, &under);
        return transform_selection(doc, map, Quality::Final);
    }
    layer.write_canvas(from, &vec![[0.0; 4]; clip.data.len()]);
    layer.write_canvas(to, &made);
    let (dx, dy) = layer.props.offset;
    let shift = Affine::translate((f64::from(dx), f64::from(dy)));
    layer.map_vector_mask(shift.inverse() * map * shift);
    // A mask follows the picture, scaled plainly.
    if let Some(mask) = &layer.mask
        && !layer.props.mask_unlinked
    {
        layer.mask = Some(transform_mask(mask, map, Quality::Final));
    }
    true
}
