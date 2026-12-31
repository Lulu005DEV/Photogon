//! Distortions around the centre of the frame: Pinch, Spherize, Twirl,
//! ZigZag and Polar Coordinates. Each one says where a pixel comes from.

use std::f32::consts::{PI, TAU};

use rayon::prelude::*;

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};
use super::util::bilinear;
use super::{Ctx, Values};
use crate::filter::Image;

static PINCH: Spec = Spec::new(
    "Pinch",
    Group::Distort,
    &[Param::float("Amount %", -100.0, 100.0, 50.0)],
)
.reach(Reach::Whole)
.spreads()
.tip("Squeezes the middle toward the center; negative amounts bulge it.");

static SPHERIZE: Spec = Spec::new(
    "Spherize",
    Group::Distort,
    &[
        Param::float("Amount %", -100.0, 100.0, 60.0),
        Param::choice("Mode", &["Normal", "Horizontal only", "Vertical only"], 0),
    ],
)
.reach(Reach::Whole)
.spreads();

static TWIRL: Spec = Spec::new(
    "Twirl",
    Group::Distort,
    &[Param::float("Angle (degrees)", -999.0, 999.0, 90.0)],
)
.reach(Reach::Whole)
.spreads()
.tip("Turns the middle most and the edge of the circle not at all.");

static ZIGZAG: Spec = Spec::new(
    "ZigZag",
    Group::Distort,
    &[
        Param::float("Amount", -100.0, 100.0, 30.0),
        Param::int("Ridges", 1, 20, 5),
        Param::choice(
            "Style",
            &["Pond ripples", "Out from center", "Around center"],
            0,
        ),
    ],
)
.reach(Reach::Whole)
.spreads();

static POLAR: Spec = Spec::new(
    "Polar Coordinates",
    Group::Distort,
    &[Param::choice(
        "Convert",
        &["Rectangular to polar", "Polar to rectangular"],
        0,
    )],
)
.reach(Reach::Whole)
.spreads();

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::Pinch => Some(&PINCH),
        FxKind::Spherize => Some(&SPHERIZE),
        FxKind::Twirl => Some(&TWIRL),
        FxKind::ZigZag => Some(&ZIGZAG),
        FxKind::PolarCoordinates => Some(&POLAR),
        _ => None,
    }
}

/// Builds the picture by asking, for each pixel, where in the source it comes
/// from. `from` takes the offset of the pixel from the frame's centre and
/// returns the source offset from that centre.
pub fn warp(
    image: &Image,
    ctx: &Ctx,
    from: impl Fn(f32, f32) -> (f32, f32) + Sync,
) -> Vec<[f32; 4]> {
    let f = ctx.frame;
    let cx = f.x as f32 + (f.w as f32 - 1.0) / 2.0;
    let cy = f.y as f32 + (f.h as f32 - 1.0) / 2.0;
    let (ox, oy) = (image.rect.x as f32, image.rect.y as f32);
    (0..image.data.len())
        .into_par_iter()
        .map(|i| {
            let (lx, ly) = ((i % image.width) as f32, (i / image.width) as f32);
            let (sx, sy) = from(ox + lx - cx, oy + ly - cy);
            bilinear(image, cx + sx - ox, cy + sy - oy)
        })
        .collect()
}

/// Radius of the circle the radial filters work inside.
fn radius(ctx: &Ctx) -> f32 {
    (ctx.frame.w.min(ctx.frame.h) as f32 / 2.0).max(1.0)
}

fn pinch(image: &Image, ctx: &Ctx, amount: f32) -> Vec<[f32; 4]> {
    let (r, a) = (radius(ctx), amount / 100.0);
    warp(image, ctx, |dx, dy| {
        let d = dx.hypot(dy) / r;
        if d >= 1.0 || d <= 0.0 {
            return (dx, dy);
        }
        let k = (PI / 2.0 * d).sin().powf(-a);
        (dx * k, dy * k)
    })
}

fn spherize(image: &Image, ctx: &Ctx, amount: f32, mode: usize) -> Vec<[f32; 4]> {
    let (r, a) = (radius(ctx), amount / 100.0);
    warp(image, ctx, |dx, dy| {
        let (ex, ey) = match mode {
            1 => (dx / r, 0.0),
            2 => (0.0, dy / r),
            _ => (dx / r, dy / r),
        };
        let d = ex.hypot(ey);
        if d >= 1.0 || d <= 0.0 {
            return (dx, dy);
        }
        // Bulge looks at a smaller circle than it draws; a dent, a larger one.
        let to = if a >= 0.0 {
            d.asin() * 2.0 / PI
        } else {
            (d * PI / 2.0).sin()
        };
        let k = 1.0 + (to / d - 1.0) * a.abs();
        match mode {
            1 => (dx * k, dy),
            2 => (dx, dy * k),
            _ => (dx * k, dy * k),
        }
    })
}

fn twirl(image: &Image, ctx: &Ctx, degrees: f32) -> Vec<[f32; 4]> {
    let r = radius(ctx);
    warp(image, ctx, |dx, dy| {
        let d = dx.hypot(dy) / r;
        if d >= 1.0 {
            return (dx, dy);
        }
        let turn = degrees.to_radians() * (1.0 - d) * (1.0 - d);
        let (s, c) = turn.sin_cos();
        (dx * c - dy * s, dx * s + dy * c)
    })
}

fn zigzag(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let (r, amount, ridges, style) = (radius(ctx), v[0], v[1], v[2] as usize);
    warp(image, ctx, |dx, dy| {
        let d = dx.hypot(dy);
        if d >= r || d <= 0.0 {
            return (dx, dy);
        }
        let wave = (TAU * ridges * d / r).sin();
        match style {
            0 => {
                let k = 1.0 + amount / 100.0 * 0.3 * wave;
                (dx * k, dy * k)
            }
            1 => {
                let k = 1.0 + amount / 100.0 * 0.3 * wave.abs();
                (dx * k, dy * k)
            }
            _ => {
                let turn = amount / 100.0 * 0.6 * wave;
                let (s, c) = turn.sin_cos();
                (dx * c - dy * s, dx * s + dy * c)
            }
        }
    })
}

fn polar(image: &Image, ctx: &Ctx, to_rectangular: bool) -> Vec<[f32; 4]> {
    let (w, h) = (ctx.frame.w as f32, ctx.frame.h as f32);
    let reach = (w / 2.0).hypot(h / 2.0);
    warp(image, ctx, |dx, dy| {
        if to_rectangular {
            // Output column is the angle, output row is the distance.
            let angle = (dx + w / 2.0) / w * TAU - PI;
            let dist = (dy + h / 2.0) / h * reach;
            (dist * angle.sin(), -dist * angle.cos())
        } else {
            let angle = dx.atan2(-dy);
            let dist = dx.hypot(dy);
            ((angle + PI) / TAU * w - w / 2.0, dist / reach * h - h / 2.0)
        }
    })
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::Pinch => Some(pinch(image, ctx, v[0])),
        FxKind::Spherize => Some(spherize(image, ctx, v[0], v[1] as usize)),
        FxKind::Twirl => Some(twirl(image, ctx, v[0])),
        FxKind::ZigZag => Some(zigzag(image, ctx, v)),
        FxKind::PolarCoordinates => Some(polar(image, ctx, v[0] >= 0.5)),
        _ => None,
    }
}
