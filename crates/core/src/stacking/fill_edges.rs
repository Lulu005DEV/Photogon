//! Filling the empty edges of a merged picture from what is in it.

use crate::composite::render;
use crate::doc::{Document, Layer};
use crate::geom::IRect;
use crate::paint::{Adapt, FillTo, Refill, refill};
use crate::tile::{Pixels, Plane};
use rayon::prelude::*;

/// The longest side of the picture the edges are worked out in.
pub(super) const FILLED: i32 = 1800;

/// Puts one picture of everything on top with its empty parts filled.
pub(super) fn fill_edges(doc: &mut Document) -> bool {
    let canvas = doc.canvas();
    let step = (canvas.w.max(canvas.h) + FILLED - 1) / FILLED;
    let (w, h) = (canvas.w / step, canvas.h / step);
    if w < 16 || h < 16 {
        return false;
    }
    // Filled small first: empty corners are large.
    let mut small = Document::empty(w as u32, h as u32);
    let id = {
        let layer = Layer::raster(small.allocate_id(), "all");
        small.insert_top(layer)
    };
    let mut hole = Plane::new(0u8);
    for y in 0..h {
        let rows = render(doc, IRect::new(0, y * step, w * step, step));
        let line = IRect::new(0, y, w, 1);
        let mut clear = vec![0u8; w as usize];
        let mut px = Vec::with_capacity(w as usize);
        for x in 0..w as usize {
            let (mut sum, mut n) = ([0.0f32; 4], 0.0f32);
            for r in rows.chunks_exact((w * step) as usize) {
                for p in &r[x * step as usize..(x + 1) * step as usize] {
                    (0..3).for_each(|k| sum[k] += p[k] * p[3]);
                    sum[3] += p[3];
                    n += 1.0;
                }
            }
            if sum[3] < n * 0.999 {
                clear[x] = 255;
            }
            let a = sum[3].max(1e-6);
            px.push([sum[0] / a, sum[1] / a, sum[2] / a, (sum[3] / n).min(1.0)]);
        }
        hole.write_rect(line, &clear);
        if let Some(l) = small.layer_mut(id) {
            l.write_canvas(line, &px);
        }
    }
    if hole.content_bounds().is_empty() {
        return true;
    }
    let how = Refill {
        color: Adapt::Default,
        ..Refill::default()
    };
    let mut all = Plane::new(0u8);
    all.write_rect(small.canvas(), &vec![255; small.canvas().area()]);
    let Some(made) = refill(&small, id, &hole, Some(&all), &how, None) else {
        return false;
    };
    if made.put(&mut small, id, FillTo::Layer).is_none() {
        return false;
    }
    let Some(filled) = small.layer(id).map(|l| l.read_canvas(small.canvas())) else {
        return false;
    };
    let read = |x: f64, y: f64| {
        let (x, y) = (x / f64::from(step) - 0.5, y / f64::from(step) - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = ((x - x0) as f32, (y - y0) as f32);
        let at = |x: f64, y: f64| {
            let x = x.clamp(0.0, f64::from(w) - 1.0) as usize;
            let y = y.clamp(0.0, f64::from(h) - 1.0) as usize;
            filled[y * w as usize + x]
        };
        let (a, b) = (at(x0, y0), at(x0 + 1.0, y0));
        let (c, d) = (at(x0, y0 + 1.0), at(x0 + 1.0, y0 + 1.0));
        [0, 1, 2].map(|k| {
            let top = a[k] + (b[k] - a[k]) * fx;
            top + (c[k] + (d[k] - c[k]) * fx - top) * fy
        })
    };
    let mut pixels = Pixels::new(doc.depth);
    const TALL: i32 = 256;
    for y in (0..canvas.h).step_by(TALL as usize) {
        let rect = IRect::new(0, y, canvas.w, TALL.min(canvas.h - y));
        let mut px = render(doc, rect);
        px.par_iter_mut().enumerate().for_each(|(i, p)| {
            if p[3] < 1.0 {
                let x = f64::from(i as i32 % rect.w) + 0.5;
                let y = f64::from(rect.y + i as i32 / rect.w) + 0.5;
                let c = read(x, y);
                (0..3).for_each(|k| p[k] = p[k] * p[3] + c[k] * (1.0 - p[3]));
                p[3] = 1.0;
            }
        });
        pixels.write_rect(rect, &px);
    }
    let mut layer = Layer::raster(doc.allocate_id(), "Panorama");
    layer.pixels = pixels;
    let made = doc.insert_top(layer);
    doc.active = Some(made);
    true
}
