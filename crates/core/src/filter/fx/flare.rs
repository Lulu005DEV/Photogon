//! Lens Flare: a bright glow, rays and a trail of ghosts added to the picture.

use super::kinds::FxKind;
use super::spec::{Group, Param, Spec};
use super::util::map;
use super::{Ctx, Values};
use crate::filter::Image;

const LENSES: &[&str] = &["50-300mm zoom", "35mm prime", "105mm prime", "Movie prime"];

static FLARE: Spec = Spec::new(
    "Lens Flare",
    Group::Render,
    &[
        Param::float("Brightness (%)", 10.0, 300.0, 100.0),
        Param::float("Light X (%)", 0.0, 100.0, 30.0),
        Param::float("Light Y (%)", 0.0, 100.0, 25.0),
        Param::choice("Lens type", LENSES, 0),
    ],
)
.tip("Adds light to the pixels of the layer. Place the light with the two position sliders.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    (kind == FxKind::LensFlare).then_some(&FLARE)
}

/// One ghost: where on the line through the picture's middle (0 is the light,
/// 1 the middle, 2 the far side), its size as a share of the diagonal, its
/// strength, its colour, and whether it is a bright-rimmed ring.
type Ghost = (f32, f32, f32, [f32; 3], bool);

const ZOOM: &[Ghost] = &[
    (0.35, 0.045, 0.30, [1.0, 0.6, 0.2], false),
    (0.65, 0.020, 0.45, [0.5, 1.0, 0.6], false),
    (1.00, 0.060, 0.25, [0.5, 0.6, 1.0], true),
    (1.45, 0.030, 0.40, [1.0, 0.5, 0.7], false),
    (1.90, 0.090, 0.20, [1.0, 0.9, 0.5], true),
    (2.30, 0.040, 0.30, [0.6, 0.8, 1.0], false),
];
const PRIME_35: &[Ghost] = &[
    (0.5, 0.030, 0.40, [1.0, 0.7, 0.4], false),
    (1.2, 0.070, 0.25, [0.6, 0.8, 1.0], true),
    (1.8, 0.035, 0.35, [1.0, 0.6, 0.8], false),
];
const PRIME_105: &[Ghost] = &[
    (0.30, 0.050, 0.25, [1.0, 0.8, 0.5], true),
    (0.60, 0.025, 0.40, [0.7, 1.0, 0.7], false),
    (1.10, 0.080, 0.20, [0.6, 0.7, 1.0], true),
    (1.60, 0.035, 0.35, [1.0, 0.6, 0.6], false),
    (2.10, 0.055, 0.25, [0.9, 0.9, 1.0], false),
];
const MOVIE: &[Ghost] = &[
    (0.8, 0.030, 0.35, [0.5, 0.7, 1.0], false),
    (1.3, 0.050, 0.25, [1.0, 0.7, 0.4], true),
    (1.8, 0.025, 0.35, [0.6, 0.8, 1.0], false),
];

fn soft(edge: f32, d: f32) -> f32 {
    ((edge - d) / (edge * 0.3).max(1e-3)).clamp(0.0, 1.0)
}

fn flare(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let (bright, f) = (v[0] / 100.0, ctx.frame);
    let light = (
        f.x as f32 + v[1] / 100.0 * f.w as f32,
        f.y as f32 + v[2] / 100.0 * f.h as f32,
    );
    let middle = (f.x as f32 + f.w as f32 / 2.0, f.y as f32 + f.h as f32 / 2.0);
    let axis = (middle.0 - light.0, middle.1 - light.1);
    let diag = (f.w as f32).hypot(f.h as f32).max(1.0);
    let lens = v[3] as usize;
    let ghosts = [ZOOM, PRIME_35, PRIME_105, MOVIE][lens.min(3)];
    map(image, |x, y| {
        let (px, py) = (
            (image.rect.x as isize + x) as f32 + 0.5,
            (image.rect.y as isize + y) as f32 + 0.5,
        );
        let (dx, dy) = (px - light.0, py - light.1);
        let d = dx.hypot(dy) / diag;
        let angle = dy.atan2(dx);
        let rays = (0.5 + 0.5 * (angle * 9.0).cos()).powi(6) * (-d * 5.0).exp();
        let glow = 0.95 * (-(d / 0.03).powi(2)).exp() + 0.25 / (1.0 + (d / 0.10).powi(2));
        let streak = if lens == 3 {
            0.8 * (-(dy / diag / 0.004).powi(2)).exp() * (-d * 3.0).exp()
        } else {
            0.0
        };
        let mut add = [1.0, 0.95, 0.85].map(|c| c * (glow + 0.35 * rays + streak));
        for &(t, size, strength, colour, ring) in ghosts {
            let (gx, gy) = (light.0 + axis.0 * t, light.1 + axis.1 * t);
            let g = (px - gx).hypot(py - gy) / diag;
            let body = soft(size, g)
                * if ring {
                    0.35 + 0.65 * (g / size).powi(3)
                } else {
                    1.0
                };
            add.iter_mut()
                .zip(colour)
                .for_each(|(a, c)| *a += c * strength * body);
        }
        let p = image.at(x, y);
        let lit = |c: usize| image.kept(p[c] + add[c] * bright * p[3], p[3]);
        [lit(0), lit(1), lit(2), p[3]]
    })
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    (kind == FxKind::LensFlare).then(|| flare(image, ctx, v))
}
