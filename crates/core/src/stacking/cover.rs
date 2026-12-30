//! From the choice of a layer for each cell to a mask for each layer.

use rayon::prelude::*;

use super::small::{Cells, soften};
use super::tones::{LIFT, Shift};
use crate::doc::{Document, Layer, LayerId};
use crate::geom::IRect;
use crate::tile::Plane;

/// How wide the change from one layer to the next is, in cells.
const SOFT: usize = 1;

/// Where a pixel lies on the grid: the cell before it and how far past it.
fn place(v: i32, side: i32, count: usize) -> (usize, usize, f32) {
    let at = (v as f32 + 0.5) / side as f32 - 0.5;
    let first = (at.floor().max(0.0) as usize).min(count - 1);
    let next = (first + 1).min(count - 1);
    (first, next, (at - first as f32).clamp(0.0, 1.0))
}

fn mix(grid: &[f32], w: usize, x: (usize, usize, f32), y: (usize, usize, f32)) -> f32 {
    let row = |r: usize| grid[r * w + x.0] * (1.0 - x.2) + grid[r * w + x.1] * x.2;
    row(y.0) * (1.0 - y.2) + row(y.1) * y.2
}

/// Gives each layer of `ids` (bottom first) a mask that shows it where `used`
/// names it. Where two meet, the lower one goes on under the upper one, so
/// that nothing shines through.
pub(super) fn mask(doc: &mut Document, ids: &[LayerId], used: &[u8], cells: &Cells) {
    let shares: Vec<Vec<f32>> = (0..ids.len())
        .into_par_iter()
        .map(|n| {
            let mut v: Vec<f32> = used
                .iter()
                .map(|&u| f32::from(u8::from(usize::from(u) == n)))
                .collect();
            soften(&mut v, cells.w, cells.h, SOFT);
            v
        })
        .collect();
    let wide = cells.canvas.w;
    let xs: Vec<_> = (0..wide).map(|x| place(x, cells.side, cells.w)).collect();
    let mut masks: Vec<Plane<u8>> = ids.iter().map(|_| Plane::new(0)).collect();
    const TALL: i32 = 64;
    for top in (0..cells.canvas.h).step_by(TALL as usize) {
        let tall = TALL.min(cells.canvas.h - top);
        let rect = IRect::new(cells.canvas.x, cells.canvas.y + top, wide, tall);
        let solid: Vec<Vec<f32>> = ids.iter().map(|&id| coverage(doc, id, rect)).collect();
        let rows: Vec<Vec<Vec<u8>>> = (0..tall)
            .into_par_iter()
            .map(|y| {
                let line = place(top + y, cells.side, cells.h);
                let mut out = vec![vec![0u8; wide as usize]; ids.len()];
                for x in 0..wide as usize {
                    let at = y as usize * wide as usize + x;
                    // What is at or below each layer, from the bottom up.
                    let mut below = 0.0f32;
                    for n in 0..ids.len() {
                        let there = solid[n][at];
                        let share = mix(&shares[n], cells.w, xs[x], line) * there;
                        below += share;
                        let v = if below > 1e-3 { share / below } else { 0.0 };
                        out[n][x] = (v * 255.0 + 0.5) as u8;
                    }
                }
                out
            })
            .collect();
        for (n, plane) in masks.iter_mut().enumerate() {
            let data: Vec<u8> = rows.iter().flat_map(|r| r[n].iter().copied()).collect();
            plane.write_rect(rect, &data);
        }
    }
    for (id, plane) in ids.iter().zip(masks) {
        if let Some(layer) = doc.layer_mut(*id) {
            put_mask(layer, plane, cells.canvas);
        }
    }
}

fn coverage(doc: &Document, id: LayerId, rect: IRect) -> Vec<f32> {
    let Some(layer) = doc.layer(id) else {
        return vec![0.0; rect.w as usize * rect.h as usize];
    };
    let mut out: Vec<f32> = layer.read_canvas(rect).iter().map(|p| p[3]).collect();
    if let Some(mask) = layer.mask_on(Some(doc.canvas()), rect) {
        for (v, m) in out.iter_mut().zip(mask) {
            *v *= f32::from(m) / 255.0;
        }
    }
    out
}

/// Replaces the layer's mask; `plane` is in canvas coordinates and what the
/// old mask hid is already hidden in it.
fn put_mask(layer: &mut Layer, plane: Plane<u8>, canvas: IRect) {
    let (dx, dy) = layer.props.offset;
    let data = plane.read_rect(canvas);
    layer.mask = Some(Plane::from_rect(canvas.translate(-dx, -dy), &data, 0));
    layer.props.vector_mask = None;
    layer.props.mask_disabled = false;
    layer.props.mask_feather = 0.0;
    layer.props.mask_density = 1.0;
}

/// Makes the layer lighter or darker by a slowly changing amount.
pub(super) fn recolor(layer: &mut Layer, shift: &Shift, cells: &Cells) {
    let (dx, dy) = layer.props.offset;
    let channel = |c: usize| -> Vec<f32> { shift.iter().map(|s| s[c]).collect() };
    let grids = [channel(0), channel(1), channel(2)];
    let area = layer.pixels.tile_bounds();
    layer.pixels.update_rect(area, |x, y, mut p| {
        if p[3] > 0.0 {
            let x = place(x + dx - cells.canvas.x, cells.side, cells.w);
            let y = place(y + dy - cells.canvas.y, cells.side, cells.h);
            for (v, grid) in p.iter_mut().zip(&grids) {
                let factor = mix(grid, cells.w, x, y).exp();
                *v = ((*v + LIFT) * factor - LIFT).clamp(0.0, 1.0);
            }
        }
        p
    });
}
