//! A filter's reading and writing: the layer as it was, what of it may
//! change, and how the selection mixes the two.

use rayon::prelude::*;

use super::Image;
use super::apply::Plan;
use crate::doc::{Document, Layer, LayerId};
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::paint::{can_paint, selection_weights};
use crate::select;
use crate::transform::{premultiply, unpremultiply};

/// A filter about to run: the layer as it was, and where it will change.
pub(super) struct Work {
    id: LayerId,
    pub source: Layer,
    pub reach: i32,
    pub canvas: IRect,
    /// The canvas and whatever the layer has beyond it.
    pub all: IRect,
    /// What will change.
    pub region: IRect,
    /// The selection's box, or the canvas.
    pub frame: IRect,
    /// See `Image::open`.
    pub open: bool,
    /// There is one channel: red, green and blue stay the same, also where
    /// chance comes into it.
    pub one: bool,
}

impl Work {
    pub fn new(doc: &Document, id: LayerId, plan: Plan) -> Option<Self> {
        if !can_paint(doc, id) {
            return None;
        }
        let canvas = doc.canvas();
        let source = doc.layer(id)?.clone();
        let mut content = source.pixel_bounds();
        // A sheet of ink ends where the picture does. What its tiles hold
        // beyond that is nothing of its own.
        if doc.info.mode == ColorMode::Multichannel {
            content = content.intersect(canvas);
        }
        if plan.fills {
            content = canvas.union(content);
        }
        if content.is_empty() {
            return None;
        }
        let all = canvas.union(content);
        let mut region = content;
        if plan.spreads {
            region = content.inflate(plan.reach).intersect(all);
        }
        let selected = select::bounds(doc);
        for limit in [selected, plan.only].into_iter().flatten() {
            region = region.intersect(limit);
        }
        (!region.is_empty()).then_some(Self {
            id,
            source,
            open: doc.depth == crate::depth::Depth::Float,
            one: matches!(doc.info.mode, ColorMode::Gray | ColorMode::Multichannel),
            reach: plan.reach,
            canvas,
            all,
            region,
            frame: selected.unwrap_or(canvas),
        })
    }

    pub fn run(
        &self,
        doc: &mut Document,
        region: IRect,
        run: impl FnOnce(&Image, IRect, IRect) -> Vec<[f32; 4]>,
    ) {
        let rect = region.inflate(self.reach).intersect(self.all);
        let read = self.source.read_canvas(rect).into_iter();
        let image = Image {
            rect,
            width: rect.w as usize,
            height: rect.h as usize,
            open: self.open,
            data: read.map(premultiply).collect(),
        };
        let out = run(&image, self.canvas, self.frame);
        let at = |x: i32, y: i32| out[((y - rect.y) * rect.w + x - rect.x) as usize];
        self.put(doc, region, at);
    }

    /// Writes the new pixels `at` gives, premultiplied, as far as they are
    /// selected.
    pub fn put(&self, doc: &mut Document, region: IRect, at: impl Fn(i32, i32) -> [f32; 4] + Sync) {
        self.put_rows(doc, region, |y, row| {
            for (x, p) in row.iter_mut().enumerate() {
                *p = at(region.x + x as i32, y);
            }
        });
    }

    /// The same with a function that gives a whole row of `region`.
    pub fn put_rows(
        &self,
        doc: &mut Document,
        region: IRect,
        fill: impl Fn(i32, &mut [[f32; 4]]) + Sync,
    ) {
        let weights = selection_weights(doc, region);
        let mut pixels = self.source.read_canvas(region);
        let width = region.w as usize;
        let rows = pixels.par_chunks_mut(width).zip(weights.par_chunks(width));
        rows.enumerate().for_each(|(y, (row, weights))| {
            let mut made = vec![[0.0; 4]; width];
            fill(region.y + y as i32, &mut made);
            for ((p, w), mut new) in row.iter_mut().zip(weights).zip(made) {
                if self.one {
                    new = [new[0], new[0], new[0], new[3]];
                }
                let old = premultiply(*p);
                let t = f32::from(*w) / 255.0;
                *p = unpremultiply(std::array::from_fn(|c| old[c] + (new[c] - old[c]) * t));
            }
        });
        if let Some(layer) = doc.layer_mut(self.id) {
            layer.write_painted(region, &pixels);
        }
    }
}
