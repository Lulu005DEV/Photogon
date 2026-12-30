//! Blurs that leave edges alone: Surface Blur and Smart Blur.

use rayon::prelude::*;

use super::alike;
use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::{Mix, random};
use super::{Ctx, Values};
use crate::filter::Image;

static SURFACE: Spec = Spec::new(
    "Surface Blur",
    Group::Blur,
    &[
        Param::log("Radius (px)", 1.0, 100.0, 5.0),
        Param::float("Threshold (levels)", 2.0, 255.0, 15.0),
    ],
)
.reach(Reach::Setting(0, 1.0))
.tip("Smooths flat areas and keeps edges. Large radii sample sparsely.");

static SMART: Spec = Spec::new(
    "Smart Blur",
    Group::Blur,
    &[
        Param::log("Radius (px)", 1.0, 100.0, 5.0),
        Param::float("Threshold (levels)", 1.0, 100.0, 25.0),
        Param::choice("Mode", &["Normal", "Edge only", "Overlay edge"], 0),
    ],
)
.reach(Reach::Setting(0, 1.0))
.tip("Averages only the neighbors that are close in color to the center.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::SurfaceBlur => Some(&SURFACE),
        FxKind::SmartBlur => Some(&SMART),
        _ => None,
    }
}

/// How far two premultiplied pixels differ: the root-mean-square colour
/// difference (0..1) with the alpha difference counted as one more channel.
fn distance(a: [f32; 4], b: [f32; 4]) -> f32 {
    let sum: f32 = (0..4).map(|c| (a[c] - b[c]).powi(2)).sum();
    (sum / 4.0).sqrt()
}

/// Visits a square of samples around each pixel, no more than 8 per side,
/// calling `f(centre, sample)`; the lattice is shifted per pixel.
fn neighbours(
    image: &Image,
    radius: f32,
    f: impl Fn(&mut Mix, [f32; 4], [f32; 4]) + Sync,
) -> Vec<(Mix, [f32; 4])> {
    let reach = radius.ceil().max(1.0) as isize;
    let stride = (reach / 8).max(1);
    (0..image.data.len())
        .into_par_iter()
        .map(|i| {
            let (x, y) = ((i % image.width) as isize, (i / image.width) as isize);
            let centre = image.data[i];
            let mut mix = Mix::default();
            let (jx, jy) = (
                (random(x as i32, y as i32, 3) * stride as f32) as isize,
                (random(x as i32, y as i32, 4) * stride as f32) as isize,
            );
            let mut dy = -reach;
            while dy <= reach {
                let mut dx = -reach;
                while dx <= reach {
                    let (sx, sy) = (x + dx + jx - stride / 2, y + dy + jy - stride / 2);
                    f(&mut mix, centre, image.at(sx, sy));
                    dx += stride;
                }
                dy += stride;
            }
            (mix, centre)
        })
        .collect()
}

/// Surface Blur with every pixel of a small square.
fn all_around(image: &Image, reach: usize, sigma: f32) -> Vec<[f32; 4]> {
    let planes: [Vec<f32>; 4] =
        std::array::from_fn(|c| image.data.par_iter().map(|p| p[c]).collect());
    let each: Vec<&[f32]> = planes.iter().map(Vec::as_slice).collect();
    // The difference is the root of a mean of four.
    let size = (image.width, image.height);
    let done = alike::average(&each, &each, size, (reach, sigma * 2.0));
    let pixel = |i: usize| std::array::from_fn(|c| done[c][i]);
    (0..image.data.len()).into_par_iter().map(pixel).collect()
}

fn surface(image: &Image, radius: f32, threshold: f32) -> Vec<[f32; 4]> {
    let sigma = (threshold / 255.0).max(1e-3);
    let reach = radius.ceil().max(1.0) as usize;
    if reach < 16 {
        return all_around(image, reach, sigma);
    }
    let by = 0.5 / (4.0 * sigma * sigma);
    let found = neighbours(image, radius, move |mix, centre, p| {
        let d: f32 = (0..4).map(|c| (centre[c] - p[c]).powi(2)).sum();
        mix.add(p, alike::fall(d * by));
    });
    found.into_iter().map(|(mix, c)| mix.done(c)).collect()
}

fn smart(image: &Image, radius: f32, threshold: f32, mode: usize) -> Vec<[f32; 4]> {
    let limit = threshold / 255.0;
    let found = neighbours(image, radius, move |mix, centre, p| {
        if distance(centre, p) <= limit {
            mix.add(p, 1.0);
        } else {
            mix.reject();
        }
    });
    found
        .into_iter()
        .map(|(mix, c)| {
            let soft = mix.done(c);
            let edge = (mix.rejected() * 2.0).min(1.0);
            match mode {
                0 => soft,
                1 => [edge * c[3], edge * c[3], edge * c[3], c[3]],
                _ => std::array::from_fn(|i| {
                    if i < 3 {
                        soft[i] + (c[3] - soft[i]) * edge
                    } else {
                        soft[3]
                    }
                }),
            }
        })
        .collect()
}

pub(super) fn run(kind: FxKind, image: &Image, _ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::SurfaceBlur => Some(surface(image, v[0], v[1])),
        FxKind::SmartBlur => Some(smart(image, v[0], v[1], v[2] as usize)),
        _ => None,
    }
}
