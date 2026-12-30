//! Maximum and Minimum: each pixel takes the lightest or darkest value of its
//! neighbours, which grows or shrinks bright shapes.

use rayon::prelude::*;

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::{Ctx, Values};
use crate::filter::Image;

const SHAPES: &[&str] = &["Roundness", "Squareness"];

static MAXIMUM: Spec = Spec::new(
    "Maximum",
    Group::Other,
    &[
        Param::int("Radius (px)", 1, 100, 3),
        Param::choice("Preserve", SHAPES, 0),
    ],
)
.reach(Reach::Setting(0, 1.0))
.tip("Spreads light areas. Roundness grows them with an octagon that reaches the full radius along the axes and a little further than a circle on the diagonals.");

static MINIMUM: Spec = Spec::new(
    "Minimum",
    Group::Other,
    &[
        Param::int("Radius (px)", 1, 100, 3),
        Param::choice("Preserve", SHAPES, 0),
    ],
)
.reach(Reach::Setting(0, 1.0))
.spreads()
.tip("Spreads dark areas. Roundness shrinks with an octagon that reaches the full radius along the axes and a little further than a circle on the diagonals.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::Maximum => Some(&MAXIMUM),
        FxKind::Minimum => Some(&MINIMUM),
        _ => None,
    }
}

/// Largest (or smallest) value in each window of `2 * radius + 1` along rows.
fn along_rows(plane: &[f32], w: usize, radius: usize, larger: bool) -> Vec<f32> {
    let mut out = vec![0.0; plane.len()];
    out.par_chunks_mut(w)
        .zip(plane.par_chunks(w))
        .for_each(|(o, row)| {
            for (x, slot) in o.iter_mut().enumerate() {
                let window = &row[x.saturating_sub(radius)..(x + radius + 1).min(w)];
                *slot = window
                    .iter()
                    .copied()
                    .fold(window[0], |a, b| if larger { a.max(b) } else { a.min(b) });
            }
        });
    out
}

fn transpose(plane: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0.0; plane.len()];
    out.par_chunks_mut(h).enumerate().for_each(|(x, column)| {
        for (y, slot) in column.iter_mut().enumerate() {
            *slot = plane[y * w + x];
        }
    });
    out
}

fn square(plane: &[f32], w: usize, h: usize, radius: usize, larger: bool) -> Vec<f32> {
    let rows = along_rows(plane, w, radius, larger);
    let turned = along_rows(&transpose(&rows, w, h), h, radius, larger);
    transpose(&turned, h, w)
}

/// One step of a 3 by 3 neighbourhood: a plus shape or the full square.
fn step(plane: &[f32], w: usize, h: usize, full: bool, larger: bool) -> Vec<f32> {
    (0..w * h)
        .into_par_iter()
        .map(|i| {
            let (x, y) = ((i % w) as isize, (i / w) as isize);
            let mut best = plane[i];
            for (dx, dy) in [
                (-1, 0),
                (1, 0),
                (0, -1),
                (0, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
                (1, 1),
            ] {
                if !full && dx != 0 && dy != 0 {
                    continue;
                }
                let (sx, sy) = (
                    (x + dx).clamp(0, w as isize - 1),
                    (y + dy).clamp(0, h as isize - 1),
                );
                let v = plane[sy as usize * w + sx as usize];
                best = if larger { best.max(v) } else { best.min(v) };
            }
            best
        })
        .collect()
}

fn octagon(plane: &[f32], w: usize, h: usize, radius: usize, larger: bool) -> Vec<f32> {
    // A square grown by `squares` steps and a diamond by the rest make a
    // regular octagon. It reaches the full radius along the axes and covers
    // about 15% more area than a circle of that radius.
    let squares = (radius as f32 * 0.29).round() as usize;
    let diamonds = radius - squares;
    let flat = (0..squares).fold(plane.to_vec(), |p, _| step(&p, w, h, true, larger));
    (0..diamonds).fold(flat, |p, _| step(&p, w, h, false, larger))
}

/// Colors spread as the name says. A layer's transparency goes the other way,
/// as in Photoshop: Maximum eats into its edges and Minimum widens it.
fn grow(image: &Image, v: &Values, larger: bool) -> Vec<[f32; 4]> {
    let (w, h, radius) = (image.width, image.height, v[0] as usize);
    // What is not there never wins.
    let none = if larger { -1.0 } else { f32::MAX };
    let planes: Vec<Vec<f32>> = (0..4usize)
        .map(|c| {
            let own = |p: &[f32; 4]| match (c, p[3] > 0.0) {
                (3, _) => p[3],
                (_, true) => p[c] / p[3],
                (_, false) => none,
            };
            let plane: Vec<f32> = image.data.iter().map(own).collect();
            let larger = larger != (c == 3);
            if v[1] >= 0.5 {
                square(&plane, w, h, radius, larger)
            } else {
                octagon(&plane, w, h, radius, larger)
            }
        })
        .collect();
    let joined = |i: usize| {
        let a = planes[3][i];
        let color = |c: usize| if a > 0.0 { planes[c][i] * a } else { 0.0 };
        [color(0), color(1), color(2), a]
    };
    (0..w * h).map(joined).collect()
}

pub(super) fn run(kind: FxKind, image: &Image, _ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::Maximum => Some(grow(image, v, true)),
        FxKind::Minimum => Some(grow(image, v, false)),
        _ => None,
    }
}
