//! Blur Gallery (basic): Field, Iris, Tilt-Shift, Spin and Path blur. Each
//! one decides how much to blur every pixel from a few positions that the
//! dialog shows as handles on the picture. The blur is Gaussian (or along a
//! line or an arc): no bokeh, no light or noise controls, one pin per
//! effect except Field blur, which has four.

use super::kinds::FxKind;
use super::util::{bilinear, map};
use super::{Ctx, Values};
use crate::filter::{Image, sharpen};

pub(super) use super::gallery_specs::spec;

pub(super) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a).max(1e-4)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The image blurred by growing amounts, so a blur that varies from pixel
/// to pixel can be read off between two of them.
struct Levels {
    sigmas: Vec<f32>,
    images: Vec<Vec<[f32; 4]>>,
}

impl Levels {
    fn new(image: &Image, most: f32) -> Self {
        let mut sigmas = vec![0.0];
        let mut images = vec![image.data.clone()];
        if most > 0.3 {
            for k in [0.125, 0.25, 0.5, 1.0] {
                sigmas.push((most * k).max(0.3));
                images.push(sharpen::gaussian(image, most * k));
            }
        }
        Self { sigmas, images }
    }

    fn read(&self, i: usize, sigma: f32) -> [f32; 4] {
        let last = self.sigmas.len() - 1;
        let at = self.sigmas.partition_point(|&s| s < sigma).min(last);
        if at == 0 {
            return self.images[0][i];
        }
        let (a, b) = (self.sigmas[at - 1], self.sigmas[at]);
        let t = ((sigma - a) / (b - a).max(1e-4)).clamp(0.0, 1.0);
        let (p, q) = (self.images[at - 1][i], self.images[at][i]);
        std::array::from_fn(|c| p[c] + (q[c] - p[c]) * t)
    }
}

/// Blurs each pixel by `sigma(x, y)` (in canvas pixels, whatever the frame).
fn variable(image: &Image, most: f32, sigma: impl Fn(f32, f32) -> f32 + Sync) -> Vec<[f32; 4]> {
    let levels = Levels::new(image, most);
    let width = image.width;
    let (ox, oy) = (image.rect.x as f32, image.rect.y as f32);
    map(image, |x, y| {
        let s = sigma(ox + x as f32 + 0.5, oy + y as f32 + 0.5);
        levels.read(y as usize * width + x as usize, s)
    })
}

/// Where a position given in percent of the frame lies, in canvas pixels.
pub(super) fn place(ctx: &Ctx, x: f32, y: f32) -> (f32, f32) {
    let f = ctx.frame;
    (
        f.x as f32 + x / 100.0 * f.w as f32,
        f.y as f32 + y / 100.0 * f.h as f32,
    )
}

fn field(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let pins: Vec<((f32, f32), f32)> = (0..4)
        .filter(|n| v[n * 4] >= 0.5)
        .map(|n| (place(ctx, v[n * 4 + 1], v[n * 4 + 2]), v[n * 4 + 3] / 2.0))
        .collect();
    let most = pins.iter().fold(0.0f32, |m, p| m.max(p.1));
    variable(image, most, |x, y| {
        let (mut sum, mut weight) = (0.0, 0.0);
        for &((px, py), blur) in &pins {
            let w = 1.0 / ((x - px).powi(2) + (y - py).powi(2) + 25.0);
            sum += w * blur;
            weight += w;
        }
        if weight > 0.0 { sum / weight } else { 0.0 }
    })
}

fn iris(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let (cx, cy) = place(ctx, v[0], v[1]);
    let w = ctx.frame.w as f32;
    let (rx, ry) = ((v[2] / 100.0 * w).max(1.0), (v[3] / 100.0 * w).max(1.0));
    let (sin, cos) = v[4].to_radians().sin_cos();
    let (feather, blur) = (v[5] / 100.0, v[6] / 2.0);
    variable(image, blur, |x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let (u, t) = (dx * cos + dy * sin, -dx * sin + dy * cos);
        let q = (u / rx).hypot(t / ry);
        blur * smooth(1.0, 1.0 + feather, q)
    })
}

fn tilt(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let (cx, cy) = place(ctx, v[0], v[1]);
    let w = ctx.frame.w as f32;
    let (band, feather, blur) = (v[3] / 100.0 * w, (v[4] / 100.0 * w).max(1.0), v[5] / 2.0);
    let (sin, cos) = v[2].to_radians().sin_cos();
    variable(image, blur, |x, y| {
        let across = ((x - cx) * -sin + (y - cy) * cos).abs();
        blur * smooth(band, band + feather, across)
    })
}

fn spin(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let (cx, cy) = place(ctx, v[0], v[1]);
    let w = ctx.frame.w as f32;
    let (core, feather) = (v[2] / 100.0 * w, (v[3] / 100.0 * w).max(1.0));
    let turn = v[4].to_radians();
    map(image, |x, y| {
        let (gx, gy) = (
            image.rect.x as f32 + x as f32 + 0.5,
            image.rect.y as f32 + y as f32 + 0.5,
        );
        let (dx, dy) = (gx - cx, gy - cy);
        let weight = smooth(core, core + feather, dx.hypot(dy));
        let total = turn * weight;
        if total < 1e-3 {
            return image.at(x, y);
        }
        let n = 13;
        let mut sum = [0.0f32; 4];
        for k in 0..n {
            let a = total * (k as f32 / (n - 1) as f32 - 0.5);
            let (s, c) = a.sin_cos();
            let p = bilinear(
                image,
                cx + dx * c - dy * s - image.rect.x as f32 - 0.5,
                cy + dx * s + dy * c - image.rect.y as f32 - 0.5,
            );
            sum.iter_mut().zip(p).for_each(|(s, v)| *s += v / n as f32);
        }
        sum
    })
}

fn path(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let (a, b) = (place(ctx, v[0], v[1]), place(ctx, v[2], v[3]));
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = (dx * dx + dy * dy).max(1e-3);
    let dir = (dx / len2.sqrt(), dy / len2.sqrt());
    let (length, feather) = (v[4], (v[5] / 100.0 * ctx.frame.w as f32).max(1.0));
    map(image, |x, y| {
        let (gx, gy) = (
            image.rect.x as f32 + x as f32 + 0.5,
            image.rect.y as f32 + y as f32 + 0.5,
        );
        let t = (((gx - a.0) * dx + (gy - a.1) * dy) / len2).clamp(0.0, 1.0);
        let near = (gx - (a.0 + dx * t)).hypot(gy - (a.1 + dy * t));
        let reach = length * (1.0 - smooth(0.0, feather, near));
        if reach < 0.5 {
            return image.at(x, y);
        }
        let n = 17;
        let mut sum = [0.0f32; 4];
        for k in 0..n {
            let s = reach * (k as f32 / (n - 1) as f32 - 0.5);
            let p = bilinear(image, x as f32 + dir.0 * s, y as f32 + dir.1 * s);
            sum.iter_mut().zip(p).for_each(|(s, v)| *s += v / n as f32);
        }
        sum
    })
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    Some(match kind {
        FxKind::FieldBlur => field(image, ctx, v),
        FxKind::IrisBlur => iris(image, ctx, v),
        FxKind::TiltShiftBlur => tilt(image, ctx, v),
        FxKind::SpinBlur => spin(image, ctx, v),
        FxKind::PathBlur => path(image, ctx, v),
        _ => return None,
    })
}
