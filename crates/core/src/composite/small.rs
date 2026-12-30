//! A picture whose layers are made smaller before they are put together. On a
//! screen that shows a large picture at a quarter of its size this is what
//! can be seen of it, for a sixteenth of the work. It is nearly the same: the
//! average of what adjustments and styles make of pixels isn't quite what they
//! make of the average. So it is shown while something is changing, and the
//! picture itself is put together after that.

use std::collections::HashMap;

use rayon::prelude::*;

use super::small_means::{blocks, means};
use super::{RenderedTile, reach, render_parts};
use crate::cms::{ViewAids, ViewTransform};
use crate::doc::{Artboard, Document, Layer, LayerId, LayerKind};
use crate::fill::Fill;
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::tile::{Pixels, Plane, tiles_in};

/// The small layers of one picture, kept while the large ones stay the same.
#[derive(Default)]
pub struct Small {
    level: u8,
    layers: HashMap<LayerId, (Layer, Layer)>,
}

/// Whether `doc` can be shown this way at all.
pub fn can_be_small(doc: &Document, aids: &ViewAids) -> bool {
    let plain = !aids.quick_mask && aids.mask_overlay.is_none() && aids.mask_alone.is_none();
    plain
        && doc.info.mode != ColorMode::Multichannel
        && !doc.channels().iter().any(|c| c.visible)
        && reach(doc) == 0
}

/// `rect` in pixels of `1 << level`, with every one it touches.
fn shrink(rect: IRect, level: u8) -> IRect {
    let down = |v: i32| v >> level;
    let up = |v: i32| -(-v >> level);
    IRect::from_corners(
        down(rect.x),
        down(rect.y),
        up(rect.right()),
        up(rect.bottom()),
    )
}

impl Small {
    /// Draws `parts`, areas of the canvas in steps of `1 << level`. The
    /// tiles that come back count in small pixels.
    pub fn render(
        &mut self,
        doc: &Document,
        level: u8,
        parts: &[IRect],
        view: Option<&ViewTransform>,
    ) -> Vec<RenderedTile> {
        let small = self.document(doc, level);
        let whole = parts
            .iter()
            .fold(IRect::EMPTY, |all, p| all.union(shrink(*p, level)));
        let tiles: Vec<_> = tiles_in(whole.intersect(small.canvas()))
            .map(|c| (c, c.rect().intersect(whole)))
            .collect();
        render_parts(&small, &tiles, view, &ViewAids::default())
    }

    /// The picture at that size.
    pub fn document(&mut self, doc: &Document, level: u8) -> Document {
        if self.level != level {
            self.layers.clear();
            self.level = level;
        }
        self.layers.retain(|id, _| doc.layer(*id).is_some());
        let mut small = doc.clone();
        let size = shrink(doc.canvas(), level);
        (small.width, small.height) = (size.w as u32, size.h as u32);
        small.selection = None;
        for layer in doc.layers() {
            let made = self.layer(doc, layer);
            if let Some(slot) = small.layer_mut(layer.id) {
                *slot = made;
            }
        }
        small
    }

    fn layer(&mut self, doc: &Document, layer: &Layer) -> Layer {
        let known = self.layers.remove(&layer.id);
        let known = known.filter(|(large, _)| drawn_alike(large, layer));
        let (pixels, mask) = known.map_or_else(
            || {
                (
                    small_pixels(doc, layer, self.level),
                    small_mask(doc, layer, self.level),
                )
            },
            |(_, small)| (small.pixels, small.mask),
        );
        let made = Layer {
            id: layer.id,
            props: small_props(layer, self.level),
            pixels,
            mask,
        };
        self.layers.insert(layer.id, (layer.clone(), made.clone()));
        made
    }
}

/// Whether the pixels and the mask of both look the same when they are small.
fn drawn_alike(a: &Layer, b: &Layer) -> bool {
    let masks = match (&a.mask, &b.mask) {
        (None, None) => true,
        (Some(a), Some(b)) => a.same_as(b),
        _ => false,
    };
    let of = |l: &Layer| {
        let p = &l.props;
        let soft = (p.mask_disabled, p.mask_density, p.mask_feather);
        (p.offset, soft, p.vector_mask.clone())
    };
    let effects = |l: &Layer| l.props.effects.margin();
    masks && of(a) == of(b) && a.pixels.same_as(&b.pixels) && effects(a) >= effects(b)
}

fn small_props(layer: &Layer, level: u8) -> crate::doc::LayerProps {
    let by = 1.0 / (1u32 << level) as f32;
    let mut p = layer.props.clone();
    p.offset = (0, 0);
    p.effects.scale(by);
    // These are in the small mask already.
    (p.vector_mask, p.mask_disabled) = (None, false);
    (p.mask_density, p.mask_feather) = (1.0, 0.0);
    match &mut p.kind {
        LayerKind::Group { .. } | LayerKind::Adjustment(_) | LayerKind::Raster => {}
        LayerKind::Fill(fill) => {
            if let Fill::Pattern(pattern) = &mut **fill {
                pattern.scale *= by;
                let (x, y) = pattern.phase;
                pattern.phase = (x >> level, y >> level);
            }
        }
        // Their pixels are there; how they were made is of no use here.
        kind => *kind = LayerKind::Raster,
    }
    if let Some(board) = &mut p.artboard {
        let r = shrink(board.rect(), level);
        *board = Artboard {
            x: r.x,
            y: r.y,
            w: r.w as u32,
            h: r.h as u32,
            ..*board
        };
    }
    p
}

fn small_pixels(doc: &Document, layer: &Layer, level: u8) -> Pixels {
    let mut out = Pixels::new(layer.pixels.store());
    let (dx, dy) = layer.props.offset;
    // What lies outside the canvas counts as far as a style carries it in.
    let near = doc.canvas().inflate(layer.props.effects.margin());
    let area = layer.pixels.tile_bounds().translate(dx, dy).intersect(near);
    let blocks = blocks(shrink(area, level), level);
    if doc.info.mode == ColorMode::Cmyk {
        let read = |r: IRect| layer.pixels.read_inks(r.translate(-dx, -dy));
        let made = blocks.par_iter().map(|b| means(*b, level, doc, read));
        let made: Vec<_> = made.collect();
        for (block, px) in blocks.iter().zip(made) {
            out.write_inks(*block, &px);
        }
        return out;
    }
    let read = |r: IRect| layer.pixels.read_rect(r.translate(-dx, -dy));
    let made: Vec<_> = blocks
        .par_iter()
        .map(|b| means(*b, level, doc, read))
        .collect();
    for (block, px) in blocks.iter().zip(made) {
        out.write_rect(*block, &px);
    }
    out
}

fn small_mask(doc: &Document, layer: &Layer, level: u8) -> Option<Plane<u8>> {
    let canvas = doc.canvas();
    let near = canvas.inflate(layer.props.effects.margin());
    let blocks = blocks(shrink(near, level), level);
    let read = |r: IRect| {
        let cover = layer.mask_on(Some(canvas), r)?;
        let px = cover.into_iter().map(|v| [f32::from(v), 0.0, 0.0, 1.0]);
        Some(px.collect::<Vec<_>>())
    };
    read(IRect::new(0, 0, 1, 1))?;
    let made: Vec<Vec<u8>> = blocks
        .par_iter()
        .map(|b| {
            let read = |r: IRect| read(r).unwrap_or_default();
            let means = means(*b, level, doc, read);
            means.into_iter().map(|p| p[0].round() as u8).collect()
        })
        .collect();
    let mut out = Plane::new(layer.mask.as_ref().map_or(0, Plane::fill));
    for (block, px) in blocks.iter().zip(made) {
        out.write_rect(*block, &px);
    }
    Some(out)
}

#[cfg(test)]
#[path = "small_tests.rs"]
mod tests;
