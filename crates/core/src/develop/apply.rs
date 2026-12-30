//! Develop settings on a layer, as a filter.

use std::sync::Arc;

use super::plan::{Plan, Repaired};
use super::settings::Develop;
use super::source::Source;
use crate::doc::{Document, LayerId};
use crate::filter::{self, Image};
use crate::geom::IRect;

/// The layer with what is round it on the canvas, as a source. The rectangle
/// says where it lies.
pub fn layer_source(doc: &Document, id: LayerId) -> Option<(Source, IRect)> {
    let layer = doc.layer(id)?;
    let content = layer.pixel_bounds();
    if content.is_empty() {
        return None;
    }
    let rect = doc.canvas().union(content);
    let px = layer.read_canvas(rect);
    Some((
        Source::from_layer(rect.w as usize, rect.h as usize, &px),
        rect,
    ))
}

/// Develops the layer's pixels in the selection. False when nothing would
/// change. A filter cannot make the picture larger or smaller, so the crop is
/// left out.
pub fn apply_to_layer(doc: &mut Document, id: LayerId, d: &Develop) -> bool {
    let d = Develop {
        crop: None,
        ..d.clone()
    };
    if d == Develop::default() {
        return false;
    }
    let plan = filter::Plan {
        // All of it: the settings look at the picture as a whole.
        reach: 1 << 20,
        fills: false,
        spreads: false,
        only: None,
    };
    doc.in_rgb(id, None, |doc, _| {
        filter::apply_planned(doc, id, plan, |image, _, _| run(image, &d))
    })
}

fn run(image: &Image, d: &Develop) -> Vec<[f32; 4]> {
    let (w, h) = (image.width, image.data.len() / image.width.max(1));
    let straight: Vec<[f32; 4]> = image
        .data
        .iter()
        .map(|p| {
            let a = p[3].max(1e-6);
            [p[0] / a, p[1] / a, p[2] / a, p[3]]
        })
        .collect();
    let source = Arc::new(Source::from_layer(w, h, &straight));
    drop(straight);
    let made = Plan::new(&source, d, &mut Repaired::default()).whole();
    let lay = |p: [f32; 4]| [p[0] * p[3], p[1] * p[3], p[2] * p[3], p[3]];
    made.px.into_iter().map(lay).collect()
}
