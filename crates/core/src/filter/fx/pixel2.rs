//! Facet, Fragment and Mezzotint.

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::{bounded, luma, map, random};
use super::{Ctx, Values};
use crate::filter::Image;

const MEZZO: &[&str] = &[
    "Fine dots",
    "Medium dots",
    "Grainy dots",
    "Coarse dots",
    "Short lines",
    "Medium lines",
    "Long lines",
    "Short strokes",
    "Medium strokes",
    "Long strokes",
];

static FACET: Spec = Spec::new("Facet", Group::Pixelate, &[Param::int("Radius (px)", 1, 6, 3)])
    .reach(Reach::Setting(0, 1.0))
    .instant()
    .tip("Clumps pixels into flat patches with sharp edges (a Kuwahara filter). Photoshop's method is not published, so results differ.");

static FRAGMENT: Spec = Spec::new(
    "Fragment",
    Group::Pixelate,
    &[Param::float("Distance (px)", 1.0, 50.0, 4.0)],
)
.reach(Reach::Setting(0, 1.5))
.spreads()
.instant();

static MEZZOTINT: Spec = Spec::new(
    "Mezzotint",
    Group::Pixelate,
    &[Param::choice("Type", MEZZO, 1), Param::seed("Seed")],
)
.tip("Each color channel becomes black or white dots, lines or strokes.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::Facet => Some(&FACET),
        FxKind::Fragment => Some(&FRAGMENT),
        FxKind::Mezzotint => Some(&MEZZOTINT),
        _ => None,
    }
}

/// Mean and variance of brightness in one quadrant, and its mean colour.
fn quadrant(image: &Image, x: isize, y: isize, r: isize, dx: isize, dy: isize) -> (f32, [f32; 4]) {
    let (mut sum, mut sq, mut col, mut n) = (0.0, 0.0, [0.0f32; 4], 0.0);
    for j in 0..=r {
        for i in 0..=r {
            let p = image.at(x + dx * i, y + dy * j);
            let l = luma(p);
            sum += l;
            sq += l * l;
            col.iter_mut().zip(p).for_each(|(c, v)| *c += v);
            n += 1.0;
        }
    }
    (sq / n - (sum / n).powi(2), col.map(|c| c / n))
}

fn facet(image: &Image, radius: isize) -> Vec<[f32; 4]> {
    map(image, |x, y| {
        let mut best = (f32::MAX, image.at(x, y));
        for (dx, dy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
            let (variance, colour) = quadrant(image, x, y, radius, dx, dy);
            if variance < best.0 {
                best = (variance, colour);
            }
        }
        best.1
    })
}

fn fragment(image: &Image, d: f32) -> Vec<[f32; 4]> {
    let k = d.round() as isize;
    map(image, |x, y| {
        let mut sum = [0.0f32; 4];
        for (dx, dy) in [(-k, -k), (k, -k), (-k, k), (k, k)] {
            let p = image.at(x + dx, y + dy);
            sum.iter_mut().zip(p).for_each(|(s, v)| *s += v / 4.0);
        }
        sum
    })
}

/// A random 0..1 value shared by every pixel of one dot, line or stroke.
fn grain(x: i32, y: i32, kind: usize, stream: u32, seed: u32) -> f32 {
    let s = seed.wrapping_mul(31).wrapping_add(stream);
    let (cx, cy) = match kind {
        0 => (x, y),
        1 => (x.div_euclid(2), y.div_euclid(2)),
        2 => (x.div_euclid(3), y.div_euclid(3)),
        3 => (x.div_euclid(5), y.div_euclid(5)),
        4..=6 => (x.div_euclid([4, 10, 24][kind - 4]), y),
        _ => {
            let len = [4, 10, 24][kind - 7];
            ((x + y).div_euclid(len), x - y)
        }
    };
    random(cx, cy, s)
}

fn mezzotint(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let (kind, seed) = (v[0] as usize, v[1] as u32);
    map(image, |lx, ly| {
        let p = image.at(lx, ly);
        let (x, y) = (image.rect.x + lx as i32, image.rect.y + ly as i32);
        let a = p[3].max(1e-6);
        let on = |c: usize| f32::from(grain(x, y, kind, c as u32, seed) < p[c] / a) * p[3];
        bounded([on(0), on(1), on(2), p[3]])
    })
}

pub(super) fn run(kind: FxKind, image: &Image, _ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::Facet => Some(facet(image, v[0] as isize)),
        FxKind::Fragment => Some(fragment(image, v[0])),
        FxKind::Mezzotint => Some(mezzotint(image, v)),
        _ => None,
    }
}
