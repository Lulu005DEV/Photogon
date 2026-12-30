//! Eyedropper colour sampling.

use super::{SampleFrom, Scope};
use crate::color::{Rgba8, from_f32};
use crate::composite::render_whole;
use crate::doc::Document;
use crate::geom::IRect;
use crate::space::Pixel;
use crate::tile::InkPx;

/// The squares the Eyedropper can average, in pixels along each side.
pub const SIZES: [i32; 7] = [1, 3, 5, 11, 31, 51, 101];

/// Average colour of a `size`×`size` area, from the composite or the active
/// layer only. `None` where there is nothing to sample.
pub fn sample_color(doc: &Document, x: i32, y: i32, size: i32, all_layers: bool) -> Option<Rgba8> {
    let scope = if all_layers {
        Scope::PICTURE
    } else {
        Scope::LAYER
    };
    sample_scoped(doc, x, y, size, scope)
}

/// As `sample_color`, from the layers `scope` names.
pub fn sample_scoped(doc: &Document, x: i32, y: i32, size: i32, scope: Scope) -> Option<Rgba8> {
    let size = size.max(1);
    let area = IRect::new(x - size / 2, y - size / 2, size, size).intersect(doc.canvas());
    if area.is_empty() {
        return None;
    }
    // The whole picture can be sampled even with no layer selected.
    average(match doc.active {
        Some(id) => scope.look(doc, id, area)?,
        None if scope == Scope::PICTURE => crate::composite::render_look(doc, area),
        None => return None,
    })
    .map(from_f32)
}

/// The average of a picture's own values at a place, all of them, from the
/// layers `scope` names: what a color picked there is made of.
pub fn sample_own(doc: &Document, (x, y): (i32, i32), size: i32, scope: Scope) -> Option<InkPx> {
    let size = size.max(1);
    let area = IRect::new(x - size / 2, y - size / 2, size, size).intersect(doc.canvas());
    if area.is_empty() {
        return None;
    }
    let seen = doc.active.and_then(|id| scope.picture(doc, id));
    average(match (&seen, doc.active_layer()) {
        (Some(view), _) => render_whole(view, area),
        (None, Some(layer)) if scope.from == SampleFrom::Current => layer.read_whole(area),
        _ => render_whole(doc, area),
    })
}

fn average<P: Pixel>(pixels: Vec<P>) -> Option<P> {
    // Weight by alpha so transparent pixels do not darken the average.
    let mut sum = [0.0f64; 5];
    let mut weight = 0.0f64;
    for p in &pixels {
        let a = f64::from(p[3]);
        weight += a;
        P::each(|i| {
            sum[i] += f64::from(p[i]) * a;
            0.0
        });
    }
    if weight <= 0.0 {
        return None;
    }
    Some(P::each(|i| match i {
        3 => 1.0,
        i => (sum[i] / weight) as f32,
    }))
}
