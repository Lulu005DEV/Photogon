//! A layer averaged down to a coarse grid over the canvas. Finding seams and
//! sharp places works on these, so big pictures do not take minutes.

use rayon::prelude::*;

use crate::doc::{Document, LayerId};
use crate::geom::IRect;

/// The longest side of the grid.
const MOST: i32 = 1200;

/// How the grid lies on the canvas.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cells {
    pub canvas: IRect,
    /// Side of a cell in pixels.
    pub side: i32,
    pub w: usize,
    pub h: usize,
}

impl Cells {
    pub fn over(canvas: IRect) -> Self {
        let side = (canvas.w.max(canvas.h) + MOST - 1) / MOST;
        let side = side.max(1);
        Self {
            canvas,
            side,
            w: ((canvas.w + side - 1) / side) as usize,
            h: ((canvas.h + side - 1) / side) as usize,
        }
    }

    pub fn len(&self) -> usize {
        self.w * self.h
    }
}

/// One layer on the grid.
pub(super) struct Small {
    /// Straight color, averaged over the pixels that are there.
    pub color: Vec<[f32; 3]>,
    /// Every pixel of the cell is solid.
    pub solid: Vec<bool>,
    /// How much fine detail there is, from the full-size pixels.
    pub detail: Vec<f32>,
}

fn light(p: [f32; 4]) -> f32 {
    (0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]) * p[3]
}

impl Small {
    pub fn of(doc: &Document, id: LayerId, cells: &Cells) -> Option<Self> {
        let layer = doc.layer(id)?;
        let row = |cy: usize| {
            // A pixel more all round, for the detail at the edges.
            let top = cells.canvas.y + cy as i32 * cells.side;
            let tall = cells.side.min(cells.canvas.bottom() - top);
            let rect = IRect::new(cells.canvas.x - 1, top - 1, cells.canvas.w + 2, tall + 2);
            let mut px = layer.read_canvas(rect);
            if let Some(mask) = layer.mask_on(Some(doc.canvas()), rect) {
                for (p, m) in px.iter_mut().zip(mask) {
                    p[3] *= f32::from(m) / 255.0;
                }
            }
            let wide = rect.w as usize;
            let lum: Vec<f32> = px.iter().map(|p| light(*p)).collect();
            let mut out = Vec::with_capacity(cells.w);
            for cx in 0..cells.w {
                let x0 = 1 + cx * cells.side as usize;
                let x1 = (x0 + cells.side as usize).min(wide - 1);
                let (mut sum, mut weight, mut detail) = ([0.0f32; 3], 0.0f32, 0.0f32);
                let (mut solid, mut count) = (true, 0.0f32);
                for y in 1..=tall as usize {
                    for x in x0..x1 {
                        let at = y * wide + x;
                        let p = px[at];
                        for c in 0..3 {
                            sum[c] += p[c] * p[3];
                        }
                        weight += p[3];
                        solid &= p[3] > 0.98;
                        let around = lum[at - 1] + lum[at + 1] + lum[at - wide] + lum[at + wide];
                        detail += (around / 4.0 - lum[at]).abs();
                        count += 1.0;
                    }
                }
                let mean = sum.map(|v| v / weight.max(1e-6));
                out.push((mean, solid && count > 0.0, detail / count.max(1.0)));
            }
            out
        };
        let rows: Vec<Vec<([f32; 3], bool, f32)>> = (0..cells.h).into_par_iter().map(row).collect();
        let mut made = Self {
            color: Vec::with_capacity(cells.len()),
            solid: Vec::with_capacity(cells.len()),
            detail: Vec::with_capacity(cells.len()),
        };
        for (color, solid, detail) in rows.into_iter().flatten() {
            made.color.push(color);
            made.solid.push(solid);
            made.detail.push(if solid { detail } else { 0.0 });
        }
        Some(made)
    }
}

/// Three box blurs, close to a Gaussian of `radius`.
pub(super) fn soften(data: &mut Vec<f32>, w: usize, h: usize, radius: usize) {
    if radius == 0 {
        return;
    }
    for _ in 0..3 {
        *data = turned_blur(&turned_blur(data, w, h, radius), h, w, radius);
    }
}

/// Blurs along the rows and turns the picture on its side.
fn turned_blur(data: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let rows: Vec<Vec<f32>> = data
        .par_chunks(w)
        .map(|row| {
            let mut sum = 0.0f64;
            let (mut from, mut to) = (0usize, 0usize);
            (0..w)
                .map(|x| {
                    let (a, b) = (x.saturating_sub(r), (x + r + 1).min(w));
                    while to < b {
                        sum += f64::from(row[to]);
                        to += 1;
                    }
                    while from < a {
                        sum -= f64::from(row[from]);
                        from += 1;
                    }
                    (sum / (b - a) as f64) as f32
                })
                .collect()
        })
        .collect();
    let mut out = vec![0.0; w * h];
    for (y, row) in rows.iter().enumerate() {
        for (x, v) in row.iter().enumerate() {
            out[x * h + y] = *v;
        }
    }
    out
}
