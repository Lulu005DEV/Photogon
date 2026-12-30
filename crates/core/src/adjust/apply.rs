//! An adjustment of the Image menu: it changes the pixels of a layer.

use rayon::prelude::*;

use super::Adjustment;
use crate::doc::{Document, Layer, LayerId};
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::paint::{can_paint, selection_weights};
use crate::select;
use crate::space::{Change, Cmyk, Lab, Linear, Own, Pixel, Rgb, Space};

/// Applies the adjustment to a raster layer, limited by the selection.
pub fn apply_to_layer(doc: &mut Document, id: LayerId, adjustment: &Adjustment) -> bool {
    if !can_paint(doc, id) {
        return false;
    }
    let Some(layer) = doc.layer(id) else {
        return false;
    };
    let mut rect = layer.pixel_bounds();
    if let Some(selected) = select::bounds(doc) {
        rect = rect.intersect(selected);
    }
    if rect.is_empty() {
        return false;
    }
    match doc.info.mode {
        ColorMode::Cmyk => adjust::<Cmyk>(doc, id, rect, adjustment),
        ColorMode::Lab => adjust::<Lab>(doc, id, rect, adjustment),
        _ if doc.is_light() => adjust::<Linear>(doc, id, rect, adjustment),
        _ => adjust::<Rgb>(doc, id, rect, adjustment),
    }
}

fn adjust<S: Space>(doc: &mut Document, id: LayerId, rect: IRect, adjustment: &Adjustment) -> bool {
    let weights = selection_weights(doc, rect);
    let own = doc.own();
    let mapper = S::mapper(adjustment, &own);
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    let (dx, dy) = layer.props.offset;
    let here = rect.translate(-dx, -dy);
    let whole = around_layer::<S>(layer, &own, rect, adjustment);
    let mut pixels = S::read(&layer.pixels, here);
    let each = pixels.par_iter_mut().zip(weights.par_iter());
    each.enumerate().for_each(|(i, (p, &w))| {
        if p[3] > 0.0 && w > 0 {
            let to = whole.as_ref().map_or_else(|| mapper.map(*p), |all| all[i]);
            let t = f32::from(w) / 255.0;
            // It changes colors, never how solid a pixel is.
            *p = S::Px::each(|k| match k {
                3 => p[3],
                k => p[k] + (to[k] - p[k]) * t,
            });
        }
    });
    S::write(&mut layer.pixels, here, &pixels);
    true
}

/// The adjusted area for the adjustments that look around a pixel, or need
/// all of an area at once.
fn around_layer<S: Space>(
    layer: &Layer,
    own: &Own,
    rect: IRect,
    adjustment: &Adjustment,
) -> Option<Vec<S::Px>> {
    let wide = rect.inflate(adjustment.reach());
    let (dx, dy) = layer.props.offset;
    if !S::needs_area(adjustment, own) {
        return None;
    }
    let read = S::read(&layer.pixels, wide.translate(-dx, -dy));
    let all = S::whole(adjustment, own, wide, &read)?;
    let (w, skip) = (wide.w as usize, (rect.x - wide.x) as usize);
    let rows = all.chunks(w).skip((rect.y - wide.y) as usize);
    let rows = rows.take(rect.h as usize);
    Some(
        rows.flat_map(|r| r[skip..skip + rect.w as usize].to_vec())
            .collect(),
    )
}
