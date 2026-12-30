//! Dehaze: takes haze out of a picture (or puts it in), using the dark
//! channel idea: in a clear scene some channel is dark somewhere near every
//! pixel, so how light that dark channel is tells how much haze lies there.

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::bounded;
use super::{Ctx, Values};
use crate::filter::{Image, sharpen};

static DEHAZE: Spec = Spec::new(
    "Dehaze",
    Group::Adjust,
    &[
        Param::float("Amount (%)", -100.0, 100.0, 50.0),
        Param::int("Window (px)", 3, 60, 15),
    ],
)
.reach(Reach::Whole)
.basic()
.tip("Own method (dark channel with a smoothed transmission map), not Adobe's. Negative amounts add haze.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    (kind == FxKind::Dehaze).then_some(&DEHAZE)
}

/// The smallest value in a square window, found one direction at a time.
fn local_min(data: &[f32], width: usize, radius: usize) -> Vec<f32> {
    let pass = |src: &[f32], stride: usize, len: usize, lines: usize, step: usize| {
        let mut out = vec![0.0; src.len()];
        for line in 0..lines {
            let start = line * step;
            for i in 0..len {
                let (lo, hi) = (i.saturating_sub(radius), (i + radius).min(len - 1));
                out[start + i * stride] = (lo..=hi)
                    .map(|j| src[start + j * stride])
                    .fold(f32::MAX, f32::min);
            }
        }
        out
    };
    let height = data.len() / width.max(1);
    let across = pass(data, 1, width, height, width);
    pass(&across, width, height, width, 1)
}

fn straight(p: [f32; 4]) -> [f32; 3] {
    let a = p[3].max(1e-6);
    [p[0] / a, p[1] / a, p[2] / a]
}

fn dehaze(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let (amount, radius) = (v[0] / 100.0, v[1] as usize);
    let colours: Vec<[f32; 3]> = image.data.iter().map(|&p| straight(p)).collect();
    let dark: Vec<f32> = colours.iter().map(|c| c[0].min(c[1]).min(c[2])).collect();
    let dark = local_min(&dark, image.width, radius);
    // The air colour: the average of the haziest tenth of a percent.
    let mut order: Vec<usize> = (0..dark.len()).collect();
    let top = (dark.len() / 1000).max(1);
    order.select_nth_unstable_by(dark.len() - top, |&a, &b| dark[a].total_cmp(&dark[b]));
    let mut air = [0.0f32; 3];
    for &i in &order[dark.len() - top..] {
        air.iter_mut()
            .zip(colours[i])
            .for_each(|(a, c)| *a += c / top as f32);
    }
    let air = air.map(|a| a.max(0.05));
    if amount < 0.0 {
        let haze = -amount * 0.6;
        return image
            .data
            .iter()
            .zip(&colours)
            .map(|(p, c)| {
                let mixed = std::array::from_fn::<f32, 3, _>(|i| c[i] + (air[i] - c[i]) * haze);
                bounded([mixed[0] * p[3], mixed[1] * p[3], mixed[2] * p[3], p[3]])
            })
            .collect();
    }
    let ratio: Vec<f32> = colours
        .iter()
        .map(|c| (c[0] / air[0]).min(c[1] / air[1]).min(c[2] / air[2]))
        .collect();
    let ratio = local_min(&ratio, image.width, radius);
    let mut map = image.clone();
    for (px, r) in map.data.iter_mut().zip(&ratio) {
        *px = [1.0 - 0.95 * amount * r, 0.0, 0.0, 1.0];
    }
    // Smoothing the map keeps the window's square edges out of the result.
    let smooth = sharpen::gaussian(&map, radius as f32 / 2.0);
    image
        .data
        .iter()
        .zip(&colours)
        .zip(&smooth)
        .map(|((p, c), t)| {
            let t = t[0].clamp(0.1, 1.0);
            let out: [f32; 3] = std::array::from_fn(|i| (c[i] - air[i]) / t + air[i]);
            bounded([out[0] * p[3], out[1] * p[3], out[2] * p[3], p[3]])
        })
        .collect()
}

pub(super) fn run(kind: FxKind, image: &Image, _ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    (kind == FxKind::Dehaze).then(|| dehaze(image, v))
}
