//! Smart Sharpen, Reduce Noise, Dust & Scratches and Despeckle.

use rayon::prelude::*;

use super::alike;
use super::kinds::FxKind;
use super::shape_blur::average;
use super::spec::{Group, Param, Reach, Spec};
use super::util::{bounded, luma, map};
use super::{Ctx, Values};
use crate::filter::{Image, median, sharpen, stylize};

static SHARPEN: Spec = Spec::new(
    "Smart Sharpen",
    Group::Sharpen,
    &[
        Param::float("Amount %", 1.0, 500.0, 100.0),
        Param::log("Radius (px)", 0.1, 64.0, 1.0),
        Param::choice("Remove", &["Gaussian blur", "Lens blur", "Motion blur"], 0),
        Param::angle("Angle (motion)", 0.0),
        Param::float("Reduce noise %", 0.0, 100.0, 10.0),
        Param::float("Fade shadows %", 0.0, 100.0, 0.0),
        Param::float("Fade highlights %", 0.0, 100.0, 0.0),
    ],
)
.reach(Reach::Setting(1, 3.0))
.tip("Sharpens by removing the chosen blur. It is not Photoshop's algorithm.");

static REDUCE: Spec = Spec::new(
    "Reduce Noise",
    Group::Noise,
    &[
        Param::float("Strength", 0.0, 10.0, 6.0),
        Param::float("Preserve details %", 0.0, 100.0, 60.0),
        Param::float("Reduce color noise %", 0.0, 100.0, 45.0),
        Param::float("Sharpen details %", 0.0, 100.0, 25.0),
    ],
)
.reach(Reach::Fixed(4))
.tip("Smooths brightness and color noise where the picture is flat.");

static DUST: Spec = Spec::new(
    "Dust & Scratches",
    Group::Noise,
    &[
        Param::int("Radius (px)", 1, 12, 2),
        Param::float("Threshold (levels)", 0.0, 255.0, 10.0),
    ],
)
.reach(Reach::Setting(0, 1.0))
.tip("Replaces pixels that stand out from their neighbors by the middle value.");

static DESPECKLE: Spec = Spec::new("Despeckle", Group::Noise, &[]).reach(Reach::Fixed(2));

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::SmartSharpen => Some(&SHARPEN),
        FxKind::ReduceNoise => Some(&REDUCE),
        FxKind::DustScratches => Some(&DUST),
        FxKind::Despeckle => Some(&DESPECKLE),
        _ => None,
    }
}

fn smooth(lo: f32, hi: f32, v: f32) -> f32 {
    let t = ((v - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn smart_sharpen(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let (amount, radius) = (v[0] / 100.0, v[1]);
    let soft = match v[2] as usize {
        1 => average(image, 0, 0.0, radius, (0.0, 1.0)),
        2 => stylize::motion(image, v[3], (radius * 2.0).ceil() as u32 + 1),
        _ => sharpen::gaussian(image, radius),
    };
    let quiet = v[4] / 100.0 * 0.12;
    let (fade_dark, fade_light) = (v[5] / 100.0, v[6] / 100.0);
    image
        .data
        .par_iter()
        .zip(soft)
        .map(|(&p, s)| {
            let l = luma(p);
            let keep = (1.0 - fade_dark * (1.0 - l * 4.0).clamp(0.0, 1.0))
                * (1.0 - fade_light * (l * 4.0 - 3.0).clamp(0.0, 1.0));
            let mut out = p;
            for c in 0..3 {
                let detail = p[c] - s[c];
                let gate = if quiet > 0.0 {
                    smooth(0.0, quiet, detail.abs())
                } else {
                    1.0
                };
                out[c] = image.kept(p[c] + detail * amount * gate * keep, p[3]);
            }
            out
        })
        .collect()
}

fn reduce_noise(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let (strength, keep, colour, crisp) = (v[0] / 10.0, v[1] / 100.0, v[2] / 100.0, v[3] / 100.0);
    let (w, h) = (image.width, image.height);
    // Brightness and two colour-difference planes of the straight colour.
    let planes: [Vec<f32>; 3] = std::array::from_fn(|k| {
        image
            .data
            .par_iter()
            .map(|p| {
                let a = p[3].max(1e-6);
                let (r, g, b) = (p[0] / a, p[1] / a, p[2] / a);
                [
                    0.299 * r + 0.587 * g + 0.114 * b,
                    b - 0.299 * r - 0.587 * g - 0.114 * b,
                    r - 0.299 * r - 0.587 * g - 0.114 * b,
                ][k]
            })
            .collect()
    });
    let sigma_y = 0.004 + 0.16 * strength * (1.0 - 0.85 * keep);
    let reach = if strength > 0.5 { 3 } else { 2 };
    let [light, blue, red] = &planes;
    let y = alike::average(&[light], &[light], (w, h), (reach, sigma_y)).swap_remove(0);
    let sigma_c = 0.02 + 0.3 * colour;
    let mut both = alike::average(&[blue, red], &[&y], (w, h), (4, sigma_c));
    let (cr, cb) = (both.swap_remove(1), both.swap_remove(0));
    let soft_y = sharpen::gaussian(
        &Image {
            rect: image.rect,
            width: w,
            height: h,
            open: false,
            data: y.iter().map(|&v| [v, v, v, 1.0]).collect(),
        },
        0.9,
    );
    map(image, |px, py| {
        let i = py as usize * w + px as usize;
        let p = image.data[i];
        let ly = y[i] + (y[i] - soft_y[i][0]) * crisp * 1.5;
        let (cbv, crv) = (
            planes[1][i] + (cb[i] - planes[1][i]) * colour,
            planes[2][i] + (cr[i] - planes[2][i]) * colour,
        );
        let (r, b) = (ly + crv, ly + cbv);
        let g = (ly - 0.299 * r - 0.114 * b) / 0.587;
        bounded([r * p[3], g * p[3], b * p[3], p[3]])
    })
}

fn dust(image: &Image, radius: f32, threshold: f32) -> Vec<[f32; 4]> {
    let middle = median::median(image, radius as isize);
    let limit = threshold / 255.0;
    image
        .data
        .iter()
        .zip(middle)
        .map(|(&p, m)| {
            let off = (0..4).map(|c| (p[c] - m[c]).abs()).fold(0.0, f32::max);
            if off > limit { m } else { p }
        })
        .collect()
}

fn despeckle(image: &Image) -> Vec<[f32; 4]> {
    let middle = median::median(image, 1);
    map(image, |x, y| {
        let l = |dx, dy| luma(image.at(x + dx, y + dy));
        let gx = l(1, -1) + 2.0 * l(1, 0) + l(1, 1) - l(-1, -1) - 2.0 * l(-1, 0) - l(-1, 1);
        let gy = l(-1, 1) + 2.0 * l(0, 1) + l(1, 1) - l(-1, -1) - 2.0 * l(0, -1) - l(1, -1);
        let edge = smooth(0.15, 0.45, gx.hypot(gy));
        let i = y as usize * image.width + x as usize;
        std::array::from_fn(|c| middle[i][c] + (image.data[i][c] - middle[i][c]) * edge)
    })
}

pub(super) fn run(kind: FxKind, image: &Image, _ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::SmartSharpen => Some(smart_sharpen(image, v)),
        FxKind::ReduceNoise => Some(reduce_noise(image, v)),
        FxKind::DustScratches => Some(dust(image, v[0], v[1])),
        FxKind::Despeckle => Some(despeckle(image)),
        _ => None,
    }
}
