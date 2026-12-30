//! Whole-image size, rotation and flips; quarter turns of single layers.

use kurbo::{Affine, Rect};

use super::layer::{free_transform, transform_bounds, transform_layer};
use super::planes::transform_mask;
use super::resample::{Quality, mapped_rect};
use crate::doc::{Document, LayerId, LayerKind, MAX_EDGE};
use crate::geom::IRect;
use crate::text::FontLibrary;
use crate::tile::InkPx;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Turn {
    Clockwise,
    CounterClockwise,
    Half,
    FlipHorizontal,
    FlipVertical,
}

impl Turn {
    /// The map for a `w` × `h` area, keeping it in the positive quadrant.
    fn map(self, w: f64, h: f64) -> Affine {
        Affine::new(match self {
            Self::Clockwise => [0.0, 1.0, -1.0, 0.0, h, 0.0],
            Self::CounterClockwise => [0.0, -1.0, 1.0, 0.0, 0.0, w],
            Self::Half => [-1.0, 0.0, 0.0, -1.0, w, h],
            Self::FlipHorizontal => [-1.0, 0.0, 0.0, 1.0, w, 0.0],
            Self::FlipVertical => [1.0, 0.0, 0.0, -1.0, 0.0, h],
        })
    }

    fn swaps_sides(self) -> bool {
        matches!(self, Self::Clockwise | Self::CounterClockwise)
    }
}

pub(super) fn transform_all(
    doc: &mut Document,
    map: Affine,
    quality: Quality,
    fonts: &mut FontLibrary,
) {
    for id in doc.root().to_vec() {
        transform_layer(doc, id, map, quality, fonts);
    }
    doc.extras.marks.map(map);
    if let Some(selection) = &doc.selection {
        doc.selection = Some(transform_mask(selection, map, quality));
    }
    for channel in &mut doc.channels {
        channel.plane = transform_mask(&channel.plane, map, quality);
    }
    for path in &mut doc.paths {
        path.map(|[x, y]| {
            let p = map * kurbo::Point::new(f64::from(x), f64::from(y));
            [p.x as f32, p.y as f32]
        });
    }
}

pub fn turn_image(doc: &mut Document, turn: Turn, fonts: &mut FontLibrary) {
    let (w, h) = (doc.width, doc.height);
    let map = turn.map(f64::from(w), f64::from(h));
    transform_all(doc, map, Quality::Automatic, fonts);
    if turn.swaps_sides() {
        (doc.width, doc.height) = (h, w);
    }
    doc.extras.marks.clip(doc.canvas());
}

/// Resamples every layer to a new image size.
pub fn resize_image(doc: &mut Document, width: u32, height: u32, fonts: &mut FontLibrary) -> bool {
    let valid = 1..=MAX_EDGE;
    if !valid.contains(&width) || !valid.contains(&height) {
        return false;
    }
    if (width, height) == (doc.width, doc.height) {
        return false;
    }
    let map = Affine::scale_non_uniform(
        f64::from(width) / f64::from(doc.width),
        f64::from(height) / f64::from(doc.height),
    );
    transform_all(doc, map, Quality::Automatic, fonts);
    (doc.width, doc.height) = (width, height);
    doc.extras.marks.clip(doc.canvas());
    true
}

/// Flips or quarter-turns one layer (or the selection) about its own centre.
pub fn turn_layer(doc: &mut Document, id: LayerId, turn: Turn, fonts: &mut FontLibrary) -> bool {
    let Some(r) = transform_bounds(doc, id) else {
        return false;
    };
    let (x, y) = (f64::from(r.x), f64::from(r.y));
    let local = turn.map(f64::from(r.w), f64::from(r.h));
    let size = mapped_rect(IRect::new(0, 0, r.w, r.h), local);
    // Whole-pixel placement keeps the turn lossless.
    let place = Affine::translate((
        x + f64::from((r.w - size.w) / 2),
        y + f64::from((r.h - size.h) / 2),
    ));
    let map = place * local * Affine::translate((-x, -y));
    free_transform(doc, id, map, Quality::Automatic, fonts)
}

/// The bottom layer, if it is a pixel layer that covers the whole canvas
/// without a gap: what people call the background.
fn opaque_bottom(doc: &Document) -> Option<LayerId> {
    let id = *doc.root().first()?;
    let layer = doc.layer(id)?;
    let solid = matches!(layer.props.kind, LayerKind::Raster)
        && layer.read_canvas(doc.canvas()).iter().all(|p| p[3] >= 1.0);
    solid.then_some(id)
}

/// Turns the whole image by any angle, in degrees clockwise. The canvas
/// grows to hold the corners. New corners are transparent, except on an
/// opaque background layer, where they are filled with `fill`.
pub fn rotate_image(
    doc: &mut Document,
    degrees: f64,
    fill: [u8; 4],
    fonts: &mut FontLibrary,
) -> bool {
    if !degrees.is_finite() || degrees.rem_euclid(360.0).abs() < 1e-9 {
        return false;
    }
    let (w, h) = (f64::from(doc.width), f64::from(doc.height));
    let turn = Affine::rotate(degrees.to_radians());
    let around = turn.transform_rect_bbox(Rect::new(0.0, 0.0, w, h));
    let size = |v: f64| (v - 1e-6).ceil().max(1.0);
    let (nw, nh) = (size(around.width()), size(around.height()));
    let limit = f64::from(MAX_EDGE);
    if nw > limit || nh > limit {
        return false;
    }
    let map =
        Affine::translate((nw / 2.0, nh / 2.0)) * turn * Affine::translate((-w / 2.0, -h / 2.0));
    let background = opaque_bottom(doc);
    transform_all(doc, map, Quality::Automatic, fonts);
    (doc.width, doc.height) = (nw as u32, nh as u32);
    doc.extras.marks.clip(doc.canvas());
    let canvas = doc.canvas();
    let under = doc.own().whole(fill);
    if let Some(layer) = background.and_then(|id| doc.layer_mut(id)) {
        let mut data = layer.read_whole(canvas);
        for p in &mut data {
            *p = over(*p, under);
        }
        layer.write_whole(canvas, &data);
    }
    true
}

/// `top` laid over an opaque colour.
fn over(top: InkPx, under: InkPx) -> InkPx {
    let a = top[3];
    let mix = |i: usize| top[i] * a + under[i] * (1.0 - a);
    [mix(0), mix(1), mix(2), 1.0, mix(4)]
}
