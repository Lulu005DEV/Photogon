//! Running a filter over a raster layer: which pixels it reads, which it may
//! change, and how the selection limits it.

use super::fx::{FxKind, quick};
use super::work::Work;
use super::{Filter, Image};
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::paint::selection_weights;

/// Pixels worked out at a time: 16 MB of them, which the system can hand out
/// again and again instead of finding new memory each time.
const BAND: i32 = 1_000_000;

/// What a filter needs from the layer around it.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    /// How far beyond a pixel the filter looks.
    pub reach: i32,
    /// It makes new pixels, so it fills the canvas even on an empty layer.
    pub fills: bool,
    /// It can spread pixels into transparent surroundings.
    pub spreads: bool,
    /// Nothing outside this is worked out.
    pub only: Option<IRect>,
}

/// Filters a raster layer, limited by the selection.
pub fn apply_to_layer(doc: &mut Document, id: LayerId, filter: Filter) -> bool {
    apply_within(doc, id, filter, None)
}

/// The same for only a part of the canvas, which looks exactly as it does
/// when all of it is filtered.
pub fn apply_within(doc: &mut Document, id: LayerId, filter: Filter, only: Option<IRect>) -> bool {
    filter.in_mode(doc, id, |doc| {
        if filter.fx_kind() == Some(FxKind::Average) && doc.selection.is_some() {
            return average(doc, id);
        }
        in_bands(doc, id, filter, only, |width| BAND / width)
    })
}

/// Works through the layer some rows at a time: `band` says how many for a
/// width. Working pixels take four
/// times the room of stored ones, so a large picture is never held whole.
fn in_bands(
    doc: &mut Document,
    id: LayerId,
    filter: Filter,
    only: Option<IRect>,
    band: impl Fn(i32) -> i32,
) -> bool {
    let plan = Plan {
        reach: filter.reach(),
        fills: filter.fills(),
        spreads: filter.spreads(),
        only,
    };
    let Some(work) = Work::new(doc, id, plan) else {
        return false;
    };
    if let Filter::GaussianBlur { radius } = filter
        && radius >= super::wide::FROM
    {
        super::wide::gaussian(doc, &work, radius);
        return true;
    }
    let area = work.region;
    // The surroundings are read again for each band; that must stay little.
    let band = if filter.sees_all() {
        area.h
    } else {
        band(area.w.max(1))
            .max(plan.reach.saturating_mul(4))
            .max(32)
    };
    let mut y = area.y;
    while y < area.bottom() && super::stop::wanted() {
        let part = IRect::new(area.x, y, area.w, band.min(area.bottom() - y));
        work.run(doc, part, |image, canvas, frame| {
            filter.run(image, canvas, frame)
        });
        y += band;
        if y < area.bottom() {
            super::stop::note((y - area.y) as f32 / area.h as f32);
        }
    }
    true
}

/// Average counts only the pixels inside the selection's own shape.
fn average(doc: &mut Document, id: LayerId) -> bool {
    let plan = Plan {
        reach: 0,
        fills: false,
        spreads: false,
        only: None,
    };
    let whole = selection_weights(doc, doc.canvas());
    let canvas = doc.canvas();
    apply_planned(doc, id, plan, |image, _, _| {
        let weight = |i: usize| {
            let x = image.rect.x + (i % image.width) as i32;
            let y = image.rect.y + (i / image.width) as i32;
            if canvas.contains(x, y) {
                f32::from(whole[(y * canvas.w + x) as usize])
            } else {
                0.0
            }
        };
        let [r, g, b] = quick::mean(&image.data, weight);
        let fill = |p: &[f32; 4]| [r * p[3], g * p[3], b * p[3], p[3]];
        image.data.iter().map(fill).collect()
    })
}

/// Runs `run` over the layer's pixels (premultiplied, with `plan.reach` of
/// surroundings) and writes back what it returns inside the selection.
pub fn apply_planned(
    doc: &mut Document,
    id: LayerId,
    plan: Plan,
    run: impl FnOnce(&Image, IRect, IRect) -> Vec<[f32; 4]>,
) -> bool {
    let Some(work) = Work::new(doc, id, plan) else {
        return false;
    };
    work.run(doc, work.region, run);
    true
}

#[cfg(test)]
#[path = "apply_tests.rs"]
mod tests;
