//! Lens Correction and Adaptive Wide Angle (both basic): they undo the way
//! a lens bends straight lines, with one simple model each.

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::{bilinear, map};
use super::{Ctx, Values};
use crate::filter::Image;

static LENS: Spec = Spec::new(
    "Lens Correction",
    Group::Camera,
    &[
        Param::float("Barrel (+) / Pincushion (-)", -100.0, 100.0, 0.0),
        Param::float("Red / cyan fringe", -100.0, 100.0, 0.0),
        Param::float("Blue / yellow fringe", -100.0, 100.0, 0.0),
        Param::float("Vignette", -100.0, 100.0, 0.0),
        Param::float("Vertical perspective", -100.0, 100.0, 0.0),
        Param::float("Horizontal perspective", -100.0, 100.0, 0.0),
        Param::float("Angle", -10.0, 10.0, 0.0),
        Param::float("Scale (%)", 50.0, 150.0, 100.0),
    ],
)
.reach(Reach::Whole)
.spreads()
.basic()
.tip("Fixes barrel or pincushion bending, color fringes, dark corners and slight keystone with one radial model. No lens profiles are read, and nothing is chosen automatically.");

static WIDE: Spec = Spec::new(
    "Adaptive Wide Angle",
    Group::Camera,
    &[
        Param::float("Lens field of view (°)", 100.0, 230.0, 180.0),
        Param::float("Output field of view (°)", 40.0, 150.0, 110.0),
        Param::float("Scale (%)", 50.0, 200.0, 100.0),
    ],
)
.reach(Reach::Whole)
.spreads()
.basic()
.tip("Turns an equidistant fisheye picture into a rectilinear one. One lens model; no constraint lines and no automatic lens detection.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::LensCorrection => Some(&LENS),
        FxKind::AdaptiveWide => Some(&WIDE),
        _ => None,
    }
}

/// Where each output pixel reads from, given as offsets from the centre in
/// units of half the frame's diagonal, for the green channel.
type Source = dyn Fn(f32, f32) -> (f32, f32) + Sync;

fn lens_source(v: &Values) -> Box<Source> {
    let k = v[0] / 100.0 * 0.35;
    let (vp, hp) = (v[4] / 100.0 * 0.5, v[5] / 100.0 * 0.5);
    let (sin, cos) = v[6].to_radians().sin_cos();
    let scale = (v[7] / 100.0).max(0.1);
    Box::new(move |u, w| {
        let (u, w) = (u * cos - w * sin, u * sin + w * cos);
        let (u, w) = (u * (1.0 + vp * w), w * (1.0 + hp * u));
        let (u, w) = (u / scale, w / scale);
        let d = 1.0 - k * (u * u + w * w);
        (u * d, w * d)
    })
}

fn wide_source(v: &Values) -> Box<Source> {
    let lens = (v[0].to_radians() / 2.0).max(0.1);
    let out = (v[1].to_radians() / 2.0).clamp(0.1, 1.45);
    let scale = (v[2] / 100.0).max(0.1);
    Box::new(move |u, w| {
        let (u, w) = (u / scale, w / scale);
        let r = u.hypot(w);
        if r < 1e-6 {
            return (u, w);
        }
        // The angle a ray makes with the axis, then where an equidistant
        // fisheye puts it.
        let theta = (r * out.tan()).atan();
        let rho = theta / lens;
        (u / r * rho, w / r * rho)
    })
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    let (source, fringe, vignette) = match kind {
        FxKind::LensCorrection => (
            lens_source(v),
            [v[1] / 100.0 * 0.01, v[2] / 100.0 * 0.01],
            v[3],
        ),
        FxKind::AdaptiveWide => (wide_source(v), [0.0, 0.0], 0.0),
        _ => return None,
    };
    let f = ctx.frame;
    let (cx, cy) = (f.x as f32 + f.w as f32 / 2.0, f.y as f32 + f.h as f32 / 2.0);
    let norm = (f.w as f32).hypot(f.h as f32) / 2.0;
    let (ox, oy) = (image.rect.x as f32, image.rect.y as f32);
    Some(map(image, |x, y| {
        let (u, w) = (
            (ox + x as f32 + 0.5 - cx) / norm,
            (oy + y as f32 + 0.5 - cy) / norm,
        );
        let (su, sw) = source(u, w);
        let at = |scale: f32, channel: usize| {
            let (px, py) = (
                cx + su * scale * norm - ox - 0.5,
                cy + sw * scale * norm - oy - 0.5,
            );
            bilinear(image, px, py)[channel]
        };
        let g = {
            let (px, py) = (cx + su * norm - ox - 0.5, cy + sw * norm - oy - 0.5);
            bilinear(image, px, py)
        };
        let shade = (1.0 + vignette / 100.0 * (u * u + w * w).min(1.5)).max(0.0);
        let alpha = g[3];
        [
            (at(1.0 + fringe[0], 0) * shade).min(alpha),
            (g[1] * shade).min(alpha),
            (at(1.0 + fringe[1], 2) * shade).min(alpha),
            alpha,
        ]
    }))
}
