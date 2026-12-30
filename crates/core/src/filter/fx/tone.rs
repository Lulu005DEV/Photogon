//! Shadows/Highlights, Clarity, Grain and HDR Toning: tone tools that look at
//! a neighbourhood, so they run as filters (listed under Image > Adjustments).

use super::kinds::FxKind;
use super::noisefn::value;
use super::spec::{Group, Param, Reach, Spec};
use super::util::{bounded, map, random};
use super::{Ctx, Values};
use crate::filter::{Image, sharpen};

static SHADOWS: Spec = Spec::new(
    "Shadows/Highlights",
    Group::Adjust,
    &[
        Param::float("Shadows (%)", 0.0, 100.0, 35.0),
        Param::float("Highlights (%)", 0.0, 100.0, 0.0),
        Param::float("Shadows tone (%)", 1.0, 100.0, 50.0),
        Param::log("Shadows radius (px)", 1.0, 250.0, 30.0),
        Param::float("Highlights tone (%, 0 = as shadows)", 0.0, 100.0, 50.0),
        Param::float("Highlights radius (px, 0 = as shadows)", 0.0, 250.0, 30.0),
        Param::float("Color", -100.0, 100.0, 20.0),
        Param::float("Midtone", -100.0, 100.0, 0.0),
        Param::float("Black clip (%)", 0.0, 50.0, 0.01),
        Param::float("White clip (%)", 0.0, 50.0, 0.01),
    ],
)
.reach(Reach::Larger(3, 5, 4.0))
.tip("Lifts dark areas and pulls bright ones down, judged from the surroundings.");

static CLARITY: Spec = Spec::new(
    "Clarity",
    Group::Adjust,
    &[
        Param::float("Amount (%)", -100.0, 100.0, 40.0),
        Param::log("Radius (px)", 2.0, 200.0, 20.0),
    ],
)
.reach(Reach::Setting(1, 3.0))
.tip("Local contrast in the midtones, from a wide, gentle sharpen of the brightness.");

static GRAIN: Spec = Spec::new(
    "Grain",
    Group::Adjust,
    &[
        Param::float("Amount (%)", 0.0, 100.0, 25.0),
        Param::float("Size (px)", 1.0, 20.0, 3.0),
        Param::float("Roughness (%)", 0.0, 100.0, 50.0),
        Param::seed("Seed"),
    ],
)
.tip("Film grain, strongest in the midtones, the same on every channel.");

static HDR: Spec = Spec::new(
    "HDR Toning",
    Group::Adjust,
    &[
        Param::float("Exposure (stops)", -5.0, 5.0, 0.0),
        Param::float("Gamma", 0.1, 4.0, 1.0),
        Param::log("Radius (px)", 1.0, 250.0, 30.0),
        Param::float("Strength (%)", 0.0, 100.0, 60.0),
        Param::float("Detail (%)", 0.0, 300.0, 120.0),
        Param::float("Saturation (%)", -100.0, 100.0, 20.0),
    ],
)
.reach(Reach::Whole)
.basic()
.tip("Local tone mapping: it squeezes the broad brightness range and keeps the fine detail. One method, no curve or presets.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::ShadowsHighlights => Some(&SHADOWS),
        FxKind::Clarity => Some(&CLARITY),
        FxKind::Grain => Some(&GRAIN),
        FxKind::HdrToning => Some(&HDR),
        _ => None,
    }
}

pub(super) fn straight(p: [f32; 4]) -> [f32; 3] {
    let a = p[3].max(1e-6);
    [p[0] / a, p[1] / a, p[2] / a]
}

pub(super) fn lum3(c: [f32; 3]) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

/// Puts a straight colour back as a premultiplied pixel with alpha `a`.
pub(super) fn pack(c: [f32; 3], a: f32) -> [f32; 4] {
    bounded([c[0] * a, c[1] * a, c[2] * a, a])
}

fn clarity(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let amount = v[0] / 100.0;
    let blurred = sharpen::gaussian(image, v[1] / 2.0);
    let width = image.width;
    map(image, |x, y| {
        let p = image.at(x, y);
        let c = straight(p);
        let l = lum3(c);
        let near = lum3(straight(blurred[y as usize * width + x as usize]));
        let midtones = 4.0 * l.clamp(0.0, 1.0) * (1.0 - l.clamp(0.0, 1.0));
        pack(c.map(|c| c + amount * (l - near) * midtones * 1.5), p[3])
    })
}

/// The grain at a place of the picture, about -0.5 to 0.5.
pub fn film_grain((x, y): (i32, i32), size: f32, rough: f32, seed: u32) -> f32 {
    let blotch = value(x as f32 / size, y as f32 / size, seed) - 0.5;
    let speck = random(x, y, seed.wrapping_add(5)) - 0.5;
    blotch * (1.0 - rough) * 1.6 + speck * rough
}

fn grain(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let (amount, size, rough, seed) = (v[0] / 100.0, v[1], v[2] / 100.0, v[3] as u32);
    map(image, |x, y| {
        let at = (image.rect.x + x as i32, image.rect.y + y as i32);
        let noise = film_grain(at, size, rough, seed);
        let p = image.at(x, y);
        let c = straight(p);
        let mid = 1.0 - (2.0 * lum3(c).clamp(0.0, 1.0) - 1.0).powi(2);
        pack(c.map(|c| c + noise * amount * 0.7 * mid), p[3])
    })
}

pub(super) fn run(kind: FxKind, image: &Image, _ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::ShadowsHighlights => Some(super::shadows::run(image, v)),
        FxKind::Clarity => Some(clarity(image, v)),
        FxKind::Grain => Some(grain(image, v)),
        FxKind::HdrToning => Some(super::hdr_tone::hdr(image, v)),
        _ => None,
    }
}
