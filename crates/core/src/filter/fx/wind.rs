//! Wind and Diffuse.

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::{luma, map, random};
use super::{Ctx, Values};
use crate::filter::Image;

static WIND: Spec = Spec::new(
    "Wind",
    Group::Stylise,
    &[
        Param::choice("Method", &["Wind", "Blast", "Stagger"], 0),
        Param::choice("Direction", &["From the right", "From the left"], 0),
        Param::float("Length (px)", 2.0, 100.0, 12.0),
    ],
)
.reach(Reach::Setting(2, 3.0))
.spreads()
.tip("Streaks run sideways from bright or dark edges. Blast is longer; Stagger jitters each row. Turn the layer first for other directions.");

static DIFFUSE: Spec = Spec::new(
    "Diffuse",
    Group::Stylise,
    &[
        Param::choice(
            "Mode",
            &["Normal", "Darken only", "Lighten only", "Anisotropic"],
            0,
        ),
        Param::seed("Seed"),
    ],
)
.reach(Reach::Fixed(1))
.spreads();

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::Wind => Some(&WIND),
        FxKind::Diffuse => Some(&DIFFUSE),
        _ => None,
    }
}

/// Each pixel looks upwind for the nearest edge whose streak reaches it.
fn wind(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let (method, from_left, length) = (v[0] as usize, v[1] >= 0.5, v[2]);
    let step: isize = if from_left { -1 } else { 1 };
    let longest = length * [1.0, 2.5, 1.0][method.min(2)];
    let (ox, oy) = (image.rect.x, image.rect.y);
    map(image, |x, y| {
        let here = image.at(x, y);
        let jitter = if method == 2 {
            (random(0, oy + y as i32, 9) * 4.0) as isize
        } else {
            0
        };
        for d in 1..=longest.ceil() as isize {
            let sx = x + step * (d + jitter);
            let (source, beyond) = (image.at(sx, y), image.at(sx - step, y));
            if (luma(source) - luma(beyond)).abs() < 0.12 {
                continue;
            }
            let share = random(ox + sx as i32, oy + y as i32, 3);
            let reach = longest
                * if method == 1 {
                    0.5 + 0.5 * share
                } else {
                    0.3 + 0.7 * share
                };
            if (d as f32) <= reach {
                let mix = 0.35 + 0.65 * (1.0 - d as f32 / reach);
                return std::array::from_fn(|i| here[i] + (source[i] - here[i]) * mix);
            }
        }
        here
    })
}

const AROUND: [(isize, isize); 9] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (0, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

fn diffuse(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let (mode, seed) = (v[0] as usize, (v[1] as u32).wrapping_mul(7));
    map(image, |x, y| {
        let (cx, cy) = (image.rect.x + x as i32, image.rect.y + y as i32);
        let pick = |stream: u32| {
            let n = (random(cx, cy, seed.wrapping_add(stream)) * 9.0) as usize;
            let (dx, dy) = AROUND[n.min(8)];
            image.at(x + dx, y + dy)
        };
        let (here, there) = (image.at(x, y), pick(1));
        match mode {
            0 => there,
            1 if luma(there) < luma(here) => there,
            2 if luma(there) > luma(here) => there,
            3 => {
                let other = pick(2);
                let gap = |p| (luma(p) - luma(here)).abs();
                if gap(other) < gap(there) {
                    other
                } else {
                    there
                }
            }
            _ => here,
        }
    })
}

pub(super) fn run(kind: FxKind, image: &Image, _ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::Wind => Some(wind(image, v)),
        FxKind::Diffuse => Some(diffuse(image, v)),
        _ => None,
    }
}
