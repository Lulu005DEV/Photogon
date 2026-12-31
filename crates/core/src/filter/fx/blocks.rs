//! Extrude (blocks) and Tiles.

use rayon::prelude::*;

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::{bounded, luma, map, random};
use super::{Ctx, Values};
use crate::filter::Image;

static EXTRUDE: Spec = Spec::new(
    "Extrude",
    Group::Stylise,
    &[
        Param::int("Block size (px)", 2, 255, 30),
        Param::int("Depth (px)", 1, 255, 30),
        Param::angle("Lean", -135.0),
    ],
)
.reach(Reach::Whole)
.spreads()
.basic()
.tip("Blocks only, leaning one way (no pyramids, no perspective toward the middle). Bright blocks rise higher; sides are shaded. Depth is capped at 12 blocks.");

static TILES: Spec = Spec::new(
    "Tiles",
    Group::Stylise,
    &[
        Param::int("Tiles across", 2, 99, 10),
        Param::int("Max offset (%)", 1, 99, 10),
        Param::choice(
            "Fill empty area with",
            &["White", "Black", "Inverse image", "Unaltered image"],
            0,
        ),
        Param::seed("Seed"),
    ],
)
.reach(Reach::Whole)
.spreads()
.tip("Photoshop fills with the foreground or background color; here pick white or black instead.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::Extrude => Some(&EXTRUDE),
        FxKind::Tiles => Some(&TILES),
        _ => None,
    }
}

/// The colour and height of every block, on a grid anchored to the canvas.
struct Grid {
    first: (i32, i32),
    width: usize,
    cells: Vec<([f32; 4], f32)>,
}

impl Grid {
    fn new(image: &Image, size: i32, margin: i32) -> Self {
        let r = image.rect;
        let (i0, i1) = (
            r.x.div_euclid(size) - margin,
            (r.x + r.w - 1).div_euclid(size) + margin,
        );
        let (j0, j1) = (
            r.y.div_euclid(size) - margin,
            (r.y + r.h - 1).div_euclid(size) + margin,
        );
        let width = (i1 - i0 + 1) as usize;
        let cells = (0..(j1 - j0 + 1) as usize * width)
            .into_par_iter()
            .map(|n| {
                let (i, j) = (i0 + (n % width) as i32, j0 + (n / width) as i32);
                let mut sum = [0.0f32; 4];
                for (a, b) in (0..9).map(|k| (k % 3, k / 3)) {
                    let x = i * size + (a * 2 + 1) * size / 6 - r.x;
                    let y = j * size + (b * 2 + 1) * size / 6 - r.y;
                    let p = image.at(x as isize, y as isize);
                    sum.iter_mut().zip(p).for_each(|(s, c)| *s += c / 9.0);
                }
                (sum, luma(sum))
            })
            .collect();
        Self {
            first: (i0, j0),
            width,
            cells,
        }
    }

    fn get(&self, i: i32, j: i32) -> ([f32; 4], f32) {
        let at = (j - self.first.1) as usize * self.width + (i - self.first.0) as usize;
        self.cells.get(at).copied().unwrap_or(([0.0; 4], 0.0))
    }
}

/// The part of 0..1 along a lean at which a point is inside a block: `p`
/// minus `t` times `lean` must lie in `from..from + size`.
fn window(p: f32, from: i32, size: i32, lean: f32, span: (f32, f32)) -> (f32, f32) {
    let (lo, hi) = (from as f32, (from + size) as f32);
    if lean.abs() < 1e-4 {
        return if p >= lo && p < hi { span } else { (1.0, 0.0) };
    }
    let (a, b) = ((p - hi) / lean, (p - lo) / lean);
    (span.0.max(a.min(b)), span.1.min(a.max(b)))
}

fn extrude(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let size = v[0] as i32;
    let reach = v[1].min(12.0 * size as f32);
    let (sin, cos) = v[2].to_radians().sin_cos();
    let k = (reach / size as f32).ceil() as i32 + 1;
    let grid = Grid::new(image, size, k + 1);
    let (ox, oy) = (image.rect.x, image.rect.y);
    map(image, |x, y| {
        let (px, py) = ((ox + x as i32) as f32 + 0.5, (oy + y as i32) as f32 + 0.5);
        let (ci, cj) = (
            (ox + x as i32).div_euclid(size),
            (oy + y as i32).div_euclid(size),
        );
        let mut best: Option<(f32, [f32; 4])> = None;
        for j in cj - k..=cj + k {
            for i in ci - k..=ci + k {
                let (colour, h) = grid.get(i, j);
                let span = window(px, i * size, size, cos * h * reach, (0.0, 1.0));
                let span = window(py, j * size, size, sin * h * reach, span);
                if span.0 > span.1 {
                    continue;
                }
                let top = span.1 >= 0.999;
                let rank = h + if top { 1e-3 } else { 0.0 };
                let shade = if top { 1.0 } else { 0.6 };
                if best.is_none_or(|(r, _)| rank > r) {
                    best = Some((
                        rank,
                        [
                            colour[0] * shade,
                            colour[1] * shade,
                            colour[2] * shade,
                            colour[3],
                        ],
                    ));
                }
            }
        }
        best.map_or(image.at(x, y), |(_, c)| bounded(c))
    })
}

fn tiles(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let f = ctx.frame;
    let tile = ((f.w as f32 / v[0]).ceil() as i32).max(1);
    let (off, fill, seed) = (v[1] / 100.0 * tile as f32, v[2] as usize, v[3] as u32);
    map(image, |x, y| {
        let (u, w) = (image.rect.x + x as i32 - f.x, image.rect.y + y as i32 - f.y);
        let (ci, cj) = (u.div_euclid(tile), w.div_euclid(tile));
        let mut best: Option<(f32, [f32; 4])> = None;
        for j in cj - 1..=cj + 1 {
            for i in ci - 1..=ci + 1 {
                let dx = ((random(i, j, seed) * 2.0 - 1.0) * off).round() as i32;
                let dy = ((random(i, j, seed + 1) * 2.0 - 1.0) * off).round() as i32;
                let (x0, y0) = (i * tile + dx, j * tile + dy);
                let z = random(i, j, seed + 2);
                if u >= x0
                    && u < x0 + tile
                    && w >= y0
                    && w < y0 + tile
                    && best.is_none_or(|(b, _)| z > b)
                {
                    best = Some((z, image.at(x - dx as isize, y - dy as isize)));
                }
            }
        }
        let here = image.at(x, y);
        let a = here[3];
        best.map_or_else(
            || match fill {
                0 => [a, a, a, a],
                1 => [0.0, 0.0, 0.0, a],
                2 => [a - here[0], a - here[1], a - here[2], a],
                _ => here,
            },
            |(_, c)| c,
        )
    })
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::Extrude => Some(extrude(image, v)),
        FxKind::Tiles => Some(tiles(image, ctx, v)),
        _ => None,
    }
}
