//! Clouds, Difference Clouds and Fibres: textures made from noise, in the
//! foreground and background colours (the dialog starts from the ones in the
//! toolbox).

use super::kinds::FxKind;
use super::noisefn::{fractal, value};
use super::spec::{Group, Param, Reach, Spec};
use super::util::{bounded, map};
use super::{Ctx, Values};
use crate::filter::Image;

static CLOUDS: Spec = Spec::new(
    "Clouds",
    Group::Render,
    &[
        Param::red("Foreground", 0.0),
        Param::green(0.0),
        Param::blue(0.0),
        Param::red("Background", 1.0),
        Param::green(1.0),
        Param::blue(1.0),
        Param::log("Scale (px)", 10.0, 2000.0, 200.0),
        Param::float("Contrast", 0.5, 3.0, 1.5),
        Param::seed("Seed"),
    ],
)
.reach(Reach::Own)
.fills()
.palette()
.instant()
.tip("Replaces the layer (or the selection) with clouds between the two colors.");

static DIFFERENCE: Spec = Spec::new(
    "Difference Clouds",
    Group::Render,
    &[
        Param::red("Foreground", 0.0),
        Param::green(0.0),
        Param::blue(0.0),
        Param::red("Background", 1.0),
        Param::green(1.0),
        Param::blue(1.0),
        Param::log("Scale (px)", 10.0, 2000.0, 200.0),
        Param::float("Contrast", 0.5, 3.0, 1.5),
        Param::seed("Seed"),
    ],
)
.fills()
.palette()
.instant()
.tip("Clouds laid over the picture with the Difference blend; use it again to deepen the veins.");

static FIBRES: Spec = Spec::new(
    "Fibers",
    Group::Render,
    &[
        Param::red("Foreground", 0.0),
        Param::green(0.0),
        Param::blue(0.0),
        Param::red("Background", 1.0),
        Param::green(1.0),
        Param::blue(1.0),
        Param::int("Variance", 1, 64, 16),
        Param::int("Strength", 1, 64, 4),
        Param::seed("Seed"),
    ],
)
.fills()
.palette()
.basic()
.tip("Vertical strands. Higher variance gives shorter strands; higher strength gives thinner ones. Photoshop's method is not published, so the look differs.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::Clouds => Some(&CLOUDS),
        FxKind::DifferenceClouds => Some(&DIFFERENCE),
        FxKind::Fibres => Some(&FIBRES),
        _ => None,
    }
}

/// A point between the foreground (0) and the background (1).
fn between(v: &Values, t: f32) -> [f32; 3] {
    std::array::from_fn(|c| v[c] + (v[3 + c] - v[c]) * t)
}

fn clouds(image: &Image, v: &Values, difference: bool) -> Vec<[f32; 4]> {
    let (scale, contrast, seed) = (v[6], v[7], v[8] as u32);
    map(image, |x, y| {
        let (cx, cy) = (
            (image.rect.x as isize + x) as f32,
            (image.rect.y as isize + y) as f32,
        );
        let n = fractal(cx, cy, scale, 7, seed);
        let colour = between(v, ((n - 0.5) * contrast * 1.6 + 0.5).clamp(0.0, 1.0));
        let p = image.at(x, y);
        let a = p[3].max(1e-6);
        let out = if difference {
            std::array::from_fn(|c| (colour[c] - p[c] / a).abs())
        } else {
            colour
        };
        let kept = out.map(|v| image.kept(v, 1.0));
        [kept[0], kept[1], kept[2], 1.0]
    })
}

fn fibres(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let (variance, strength, seed) = (v[6], v[7], v[8] as u32);
    let across = (6.0 / (1.0 + strength * 0.5)).max(1.0);
    let along = 600.0 / variance;
    map(image, |x, y| {
        let (cx, cy) = (
            (image.rect.x as isize + x) as f32,
            (image.rect.y as isize + y) as f32,
        );
        let coarse = value(cx / across, cy / along, seed);
        let fine = value(cx / (across * 0.5), cy / (along * 0.5), seed + 17);
        let t = (((coarse * 2.0 + fine) / 3.0 - 0.5) * 2.4 + 0.5).clamp(0.0, 1.0);
        let c = between(v, t);
        bounded([c[0], c[1], c[2], 1.0])
    })
}

pub(super) fn run(kind: FxKind, image: &Image, _ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::Clouds => Some(clouds(image, v, false)),
        FxKind::DifferenceClouds => Some(clouds(image, v, true)),
        FxKind::Fibres => Some(fibres(image, v)),
        _ => None,
    }
}
