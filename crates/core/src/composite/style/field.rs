//! Row-major `f32` fields over a rectangle, and what effects do to them.

use rayon::prelude::*;

use super::edge::signed_distance;
use super::relief::{between, table_of};
use super::tent::{tent, tent_of_one};
use crate::doc::{Contour, Light, MAX_EFFECT};
use crate::geom::IRect;

/// The part of a `wide` field that covers `rect`.
pub(super) fn crop(field: &[f32], wide: IRect, rect: IRect) -> Vec<f32> {
    let stride = wide.w as usize;
    let (x, y) = ((rect.x - wide.x) as usize, (rect.y - wide.y) as usize);
    field
        .chunks_exact(stride)
        .skip(y)
        .take(rect.h as usize)
        .flat_map(|row| &row[x..x + rect.w as usize])
        .copied()
        .collect()
}

/// `shape` moved, by parts of a pixel too, with nothing coming in from
/// outside.
pub(super) fn shifted(shape: &[f32], width: usize, (dx, dy): (f32, f32)) -> Vec<f32> {
    let height = shape.len() / width.max(1);
    let (ix, iy) = (dx.floor(), dy.floor());
    let (fx, fy) = (dx - ix, dy - iy);
    let at = |x: i32, y: i32| {
        let inside = x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height;
        if inside {
            shape[y as usize * width + x as usize]
        } else {
            0.0
        }
    };
    (0..shape.len())
        .map(|i| {
            let x = (i % width) as i32 - ix as i32;
            let y = (i / width) as i32 - iy as i32;
            if fx == 0.0 && fy == 0.0 {
                return at(x, y);
            }
            let row = |y: i32| at(x, y) * (1.0 - fx) + at(x - 1, y) * fx;
            row(y) * (1.0 - fy) + row(y - 1) * fy
        })
        .collect()
}

/// `field` grown by `r` pixels (a spread, or an inner shadow's choke), measured
/// from where its soft edge says that it ends. Even a faint pixel grows nearly
/// as far as a solid one.
pub(super) fn grown(field: &[f32], w: usize, h: usize, r: f32) -> Vec<f32> {
    if r <= 0.0 {
        return field.to_vec();
    }
    let far = signed_distance(field, w, h);
    let each = field.iter().zip(far);
    each.map(|(v, d)| v.max((r + 0.5 - d).clamp(0.0, 1.0)))
        .collect()
}

/// `field` spread, then softened over what the spread leaves of `size`.
pub(super) fn softened(field: &[f32], w: usize, h: usize, size: f32, spread: f32) -> Vec<f32> {
    let size = size.clamp(0.0, MAX_EFFECT);
    let grow = size * spread.clamp(0.0, 100.0) / 100.0;
    // It grows by whole pixels.
    let mut out = grown(field, w, h, grow.round());
    softened_by(&mut out, (w, h), size - grow);
    out
}

/// Softens a field of width and height `(w, h)` over `size` pixels.
pub(super) fn softened_by(field: &mut Vec<f32>, (w, h): (usize, usize), size: f32) {
    if size == 1.0 {
        tent_of_one(field, w, h);
    } else {
        tent(field, w, h, size);
    }
}

/// Stable pseudo-random value in 0..1 for a canvas position.
fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    h = h.wrapping_mul(0x297A_2D39);
    (h >> 8) as f32 / 16_777_216.0
}

/// Roughens an effect's strength with grain. `percent` is 0 to 100.
pub(super) fn grain(alpha: &mut [f32], percent: f32, wide: IRect) {
    let amount = percent.clamp(0.0, 100.0) / 100.0;
    if amount <= 0.0 {
        return;
    }
    let w = wide.w.max(1) as usize;
    for (i, a) in alpha.iter_mut().enumerate() {
        let (x, y) = (wide.x + (i % w) as i32, wide.y + (i / w) as i32);
        *a *= 1.0 - amount * hash(x, y);
    }
}

/// A field a third of a pixel up and to the left, which is what Photoshop's
/// Anti-aliased does before a contour.
fn nudged(field: &[f32], width: usize) -> Vec<f32> {
    let width = width.max(1);
    let at = |i: usize| field.get(i).copied();
    let across = |i: usize| {
        let next = (i % width + 1 < width).then(|| at(i + 1)).flatten();
        let v = field[i];
        v + (next.unwrap_or(v) - v) / 3.0
    };
    let one = |i: usize| {
        let v = across(i);
        let below = (i + width < field.len()).then(|| across(i + width));
        v + (below.unwrap_or(v) - v) / 3.0
    };
    (0..field.len()).into_par_iter().map(one).collect()
}

/// Runs every value of a field through a contour. A straight one changes
/// nothing.
pub(super) fn contoured(field: &mut Vec<f32>, width: usize, contour: &Contour, smooth: bool) {
    let Some(table) = table_of(contour) else {
        return;
    };
    ready_for_contour(field, width, contour, smooth);
    field.par_iter_mut().for_each(|v| *v = between(&table, *v));
}

/// What Anti-aliased does to a field before its contour.
pub(super) fn ready_for_contour(
    field: &mut Vec<f32>,
    width: usize,
    contour: &Contour,
    smooth: bool,
) {
    if smooth && !contour.is_linear() {
        *field = nudged(field, width);
    }
}

/// The light angle an effect uses.
pub(super) fn angle(own: f32, global: bool, light: Light) -> f32 {
    if global { light.angle } else { own }
}

/// How far a light at `angle` throws a shadow of `distance`.
pub(super) fn throw(angle: f32, distance: f32) -> (f32, f32) {
    let (sin, cos) = angle.to_radians().sin_cos();
    // Effects only move by whole pixels.
    ((-cos * distance).round(), (sin * distance).round())
}
