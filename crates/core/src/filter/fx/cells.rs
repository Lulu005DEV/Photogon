//! Crystallize and Pointillize: the picture rebuilt from random cells and
//! dots. Cells hang on a grid anchored to the canvas, so a preview and the
//! final result always agree.

use rayon::prelude::*;

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::{bilinear, random};
use super::{Ctx, Values};
use crate::filter::Image;

static CRYSTALLIZE: Spec = Spec::new(
    "Crystallize",
    Group::Pixelate,
    &[
        Param::int("Cell size (px)", 3, 300, 12),
        Param::seed("Seed"),
    ],
)
.reach(Reach::Setting(0, 1.5))
.spreads();

static POINTILLIZE: Spec = Spec::new(
    "Pointillize",
    Group::Pixelate,
    &[
        Param::int("Cell size (px)", 3, 300, 12),
        Param::choice("Between dots", &["White", "Black", "Average color"], 0),
        Param::seed("Seed"),
    ],
)
.reach(Reach::Setting(0, 1.5))
.spreads();

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::Crystallize => Some(&CRYSTALLIZE),
        FxKind::Pointillize => Some(&POINTILLIZE),
        _ => None,
    }
}

/// The point inside grid cell `(i, j)`, in canvas coordinates.
fn seed_point(i: i32, j: i32, cell: f32, seed: u32) -> (f32, f32) {
    (
        (i as f32 + random(i, j, seed)) * cell,
        (j as f32 + random(i, j, seed + 1)) * cell,
    )
}

/// The colour around a cell's point: the middle and four spots around it.
fn cell_colour(image: &Image, p: (f32, f32), cell: f32) -> [f32; 4] {
    let (lx, ly) = (p.0 - image.rect.x as f32, p.1 - image.rect.y as f32);
    let d = cell * 0.3;
    let mut sum = [0.0f32; 4];
    for (dx, dy) in [(0.0, 0.0), (d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d)] {
        let c = bilinear(image, lx + dx, ly + dy);
        sum.iter_mut().zip(c).for_each(|(s, v)| *s += v / 5.0);
    }
    sum
}

/// For every pixel, the nearest of the points of the surrounding cells.
fn nearest(x: i32, y: i32, cell: f32, seed: u32) -> (i32, i32, f32) {
    let (ci, cj) = (
        (x as f32 / cell).floor() as i32,
        (y as f32 / cell).floor() as i32,
    );
    let mut best = (ci, cj, f32::MAX);
    for j in cj - 1..=cj + 1 {
        for i in ci - 1..=ci + 1 {
            let p = seed_point(i, j, cell, seed);
            let d = (p.0 - x as f32).hypot(p.1 - y as f32);
            if d < best.2 {
                best = (i, j, d);
            }
        }
    }
    best
}

fn crystallize(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let (cell, seed) = (v[0], v[1] as u32);
    (0..image.data.len())
        .into_par_iter()
        .map(|n| {
            let x = image.rect.x + (n % image.width) as i32;
            let y = image.rect.y + (n / image.width) as i32;
            let (i, j, _) = nearest(x, y, cell, seed);
            cell_colour(image, seed_point(i, j, cell, seed), cell)
        })
        .collect()
}

fn average(image: &Image) -> [f32; 4] {
    let n = image.data.len().max(1) as f32;
    let mut sum = [0.0f32; 4];
    for p in &image.data {
        sum.iter_mut().zip(p).for_each(|(s, v)| *s += v / n);
    }
    sum
}

fn pointillize(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let (cell, seed) = (v[0], v[2] as u32);
    let ground = match v[1] as usize {
        0 => [1.0; 4],
        1 => [0.0, 0.0, 0.0, 1.0],
        _ => average(image),
    };
    (0..image.data.len())
        .into_par_iter()
        .map(|n| {
            let x = image.rect.x + (n % image.width) as i32;
            let y = image.rect.y + (n / image.width) as i32;
            let (ci, cj) = (
                (x as f32 / cell).floor() as i32,
                (y as f32 / cell).floor() as i32,
            );
            let mut top: Option<(f32, (i32, i32))> = None;
            for j in cj - 1..=cj + 1 {
                for i in ci - 1..=ci + 1 {
                    let p = seed_point(i, j, cell, seed);
                    let reach = cell * (0.35 + 0.3 * random(i, j, seed + 2));
                    let gap = (p.0 - x as f32).hypot(p.1 - y as f32) - reach;
                    if gap < 0.0 && top.is_none_or(|(g, _)| gap < g) {
                        top = Some((gap, (i, j)));
                    }
                }
            }
            match top {
                Some((_, (i, j))) => cell_colour(image, seed_point(i, j, cell, seed), cell),
                // The ground only fills where the layer has pixels.
                None => ground.map(|g| g * image.data[n][3]),
            }
        })
        .collect()
}

pub(super) fn run(kind: FxKind, image: &Image, _ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::Crystallize => Some(crystallize(image, v)),
        FxKind::Pointillize => Some(pointillize(image, v)),
        _ => None,
    }
}
