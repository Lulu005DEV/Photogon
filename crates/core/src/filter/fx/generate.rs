//! Picture Frame and Flame: procedural drawings put over the layer.

use super::kinds::FxKind;
use super::noisefn::value;
use super::spec::{Group, Param, Spec};
use super::util::{bounded, map, random};
use super::{Ctx, Values};
use crate::filter::Image;

static FRAME: Spec = Spec::new(
    "Picture Frame",
    Group::Render,
    &[
        Param::int("Thickness (px)", 4, 400, 40),
        Param::choice("Material", &["Wood", "Stone", "Plain"], 0),
        Param::red("Color", 0.45),
        Param::green(0.28),
        Param::blue(0.12),
        Param::float("Bevel (%)", 0.0, 100.0, 40.0),
        Param::seed("Seed"),
    ],
)
.fills()
.basic()
.tip("A mitred frame round the edge of the canvas (or the selection's box): wood, stone or plain, with a bevel lit from the top left. One style only, not Photoshop's list.");

static FLAME: Spec = Spec::new(
    "Flame",
    Group::Render,
    &[
        Param::int("Flames", 1, 30, 7),
        Param::log("Height (px)", 20.0, 1500.0, 160.0),
        Param::log("Width (px)", 10.0, 600.0, 50.0),
        Param::float("Turbulence (%)", 0.0, 100.0, 50.0),
        Param::float("Base line, down from the top (%)", 0.0, 100.0, 92.0),
        Param::seed("Seed"),
    ],
)
.fills()
.basic()
.tip("Flames standing on a straight line across the picture. Photoshop's Flame follows a path; this one does not.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::PictureFrame => Some(&FRAME),
        FxKind::Flame => Some(&FLAME),
        _ => None,
    }
}

/// `rgb` laid over a premultiplied pixel with the given cover.
fn over(p: [f32; 4], rgb: [f32; 3], cover: f32) -> [f32; 4] {
    let keep = 1.0 - cover;
    bounded([
        rgb[0] * cover + p[0] * keep,
        rgb[1] * cover + p[1] * keep,
        rgb[2] * cover + p[2] * keep,
        cover + p[3] * keep,
    ])
}

fn frame(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let (f, thick, material) = (ctx.frame, v[0] as i32, v[1] as usize);
    let (base, bevel, seed) = (
        [v[2], v[3], v[4]],
        v[5] / 100.0 * thick as f32 * 0.5,
        v[6] as u32,
    );
    map(image, |x, y| {
        let (cx, cy) = (image.rect.x as isize + x, image.rect.y as isize + y);
        let (cx, cy) = (cx as i32, cy as i32);
        // Distance in from each edge; the nearest one is the side this pixel
        // belongs to, which makes the corners mitred.
        let gaps = [cy - f.y, cx - f.x, f.y + f.h - 1 - cy, f.x + f.w - 1 - cx];
        let (side, depth) = gaps
            .iter()
            .enumerate()
            .min_by_key(|&(_, d)| *d)
            .map_or((0, 0), |(s, d)| (s, *d));
        if depth >= thick || depth < 0 {
            return image.at(x, y);
        }
        let along = if side % 2 == 0 { cx } else { cy } as f32;
        let grain = match material {
            0 => 0.7 + 0.6 * value(along / 45.0, depth as f32 / 2.2 + side as f32 * 9.0, seed),
            1 => 0.75 + 0.5 * value(cx as f32 / 3.0, cy as f32 / 3.0, seed),
            _ => 1.0,
        };
        // Light comes from the top left: outer top and left rims shine, the
        // inner ones fall into shadow.
        let lit = side < 2;
        let d = depth as f32;
        let shade = if bevel > 0.5 && d < bevel {
            if lit { 1.25 } else { 0.7 }
        } else if bevel > 0.5 && d >= thick as f32 - bevel {
            if lit { 0.7 } else { 1.25 }
        } else {
            1.0
        };
        over(image.at(x, y), base.map(|c| c * grain * shade), 1.0)
    })
}

/// The heat (0 to 1) of the hottest flame at a point.
fn heat(v: &Values, f: crate::geom::IRect, px: f32, py: f32) -> f32 {
    let (count, tall, wide, turb) = (v[0] as i32, v[1], v[2], v[3] / 100.0);
    let (base, seed) = (f.y as f32 + v[4] / 100.0 * f.h as f32, v[5] as i32);
    let mut best: f32 = 0.0;
    for i in 0..count {
        let r = |s: u32| random(i, seed, s);
        let (h, w) = (tall * (0.6 + 0.4 * r(1)), wide * (0.8 + 0.4 * r(2)));
        let centre = f.x as f32 + (i as f32 + 0.3 + 0.4 * r(3)) / count as f32 * f.w as f32;
        let t = (base - py) / h;
        if !(0.0..1.0).contains(&t) {
            continue;
        }
        let sway = (value(t * 3.0 + i as f32 * 5.0, seed as f32, 4) - 0.5) * turb * w * 1.5 * t;
        let ripple = 0.75 + 0.5 * value(py / 9.0, i as f32 + 0.5, seed as u32);
        let half = (w * 0.5 * (1.0 - t).powf(1.3) * ripple).max(0.5);
        let q = ((px - centre - sway).abs() / half).min(1.0);
        best = best.max((1.0 - q).powf(1.2) * (1.0 - 0.6 * t));
    }
    best
}

fn flame(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    map(image, |x, y| {
        let (px, py) = (
            (image.rect.x as isize + x) as f32 + 0.5,
            (image.rect.y as isize + y) as f32 + 0.5,
        );
        let t = heat(v, ctx.frame, px, py);
        if t <= 0.01 {
            return image.at(x, y);
        }
        // Dark red at the edge, through orange and yellow, to a white core.
        let ramp = |a: f32, b: f32| ((t - a) / (b - a)).clamp(0.0, 1.0);
        let rgb = [1.0, 0.15 + 0.7 * ramp(0.25, 0.7), 0.7 * ramp(0.6, 1.0)];
        over(image.at(x, y), rgb, (t * 2.2).min(1.0))
    })
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    match kind {
        FxKind::PictureFrame => Some(frame(image, ctx, v)),
        FxKind::Flame => Some(flame(image, ctx, v)),
        _ => None,
    }
}
