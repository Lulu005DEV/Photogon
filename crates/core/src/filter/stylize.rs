//! Motion blur, mosaic, emboss, edge finding and vignette.

use rayon::prelude::*;

use super::Image;
use crate::geom::IRect;

/// Evaluates `f` for every pixel position in parallel.
fn map(image: &Image, f: impl Fn(isize, isize) -> [f32; 4] + Sync) -> Vec<[f32; 4]> {
    (0..image.data.len())
        .into_par_iter()
        .map(|i| f((i % image.width) as isize, (i / image.width) as isize))
        .collect()
}

/// How many steps a line of `distance` pixels takes.
pub(super) fn count(angle: f32, distance: u32) -> i32 {
    let (sin, cos) = angle.to_radians().sin_cos();
    (distance as f32 * sin.abs().max(cos.abs())).round() as i32
}

/// The steps along a line of `distance` pixels: whole ones along the axis it is
/// closer to. The line has one point more than steps, with the odd one ahead.
fn steps(angle: f32, distance: u32) -> impl Iterator<Item = (f32, f32)> {
    let (sin, cos) = angle.to_radians().sin_cos();
    let most = sin.abs().max(cos.abs());
    let count = count(angle, distance);
    let first = -(count / 2);
    // Screen y grows downwards, so positive angles go up.
    (first..=first + count).map(move |t| (t as f32 * cos / most, -(t as f32) * sin / most))
}

/// The picture between four pixels.
fn between(image: &Image, x: f32, y: f32) -> [f32; 4] {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let at = |dx: isize, dy: isize| image.at(x0 as isize + dx, y0 as isize + dy);
    let rows = [(at(0, 0), at(1, 0)), (at(0, 1), at(1, 1))];
    std::array::from_fn(|c| {
        let [top, bottom] = rows.map(|(a, b)| a[c] + (b[c] - a[c]) * fx);
        top + (bottom - top) * fy
    })
}

/// The part of the way `by` from a pixel that lies on the picture.
fn inside(image: &Image, from: (f32, f32), by: (f32, f32)) -> f32 {
    let part = |at: f32, by: f32, size: usize| {
        let room = if by > 0.0 { size as f32 - 1.0 - at } else { at };
        if by.abs() > room {
            room / by.abs()
        } else {
            1.0
        }
    };
    part(from.0, by.0, image.width).min(part(from.1, by.1, image.height))
}

pub(super) fn motion(image: &Image, angle: f32, distance: u32) -> Vec<[f32; 4]> {
    let steps: Vec<(f32, f32)> = steps(angle, distance).collect();
    map(image, |x, y| {
        let mut sum = [0.0; 4];
        for &by in &steps {
            let short = inside(image, (x as f32, y as f32), by);
            let p = between(image, x as f32 + by.0 * short, y as f32 + by.1 * short);
            sum.iter_mut().zip(p).for_each(|(s, v)| *s += v);
        }
        sum.map(|s| s / steps.len() as f32)
    })
}

/// Averages square cells aligned to the canvas.
pub(super) fn mosaic(image: &Image, cell: i32) -> Vec<[f32; 4]> {
    let cell = cell.max(1);
    let r = image.rect;
    map(image, |x, y| {
        let left = (r.x + x as i32).div_euclid(cell) * cell - r.x;
        let top = (r.y + y as i32).div_euclid(cell) * cell - r.y;
        let mut sum = [0.0; 4];
        for dy in 0..cell {
            for dx in 0..cell {
                let p = image.at((left + dx) as isize, (top + dy) as isize);
                sum.iter_mut().zip(p).for_each(|(s, v)| *s += v);
            }
        }
        sum.map(|s| s / (cell * cell) as f32)
    })
}

/// Every color on its own: how much it changes over `height` pixels in the
/// direction of the light, on a middle grey. Transparent parts count as that
/// grey too.
pub(super) fn emboss(image: &Image, angle: f32, height: f32, amount: f32) -> Vec<[f32; 4]> {
    let (sin, cos) = angle.to_radians().sin_cos();
    let (dx, dy) = (cos * height / 2.0, -sin * height / 2.0);
    map(image, |x, y| {
        let (p, x, y) = (image.at(x, y), x as f32, y as f32);
        let on_grey = |p: [f32; 4], c: usize| p[c] + 0.5 * (1.0 - p[3]);
        let a = between(image, x + dx, y + dy);
        let b = between(image, x - dx, y - dy);
        let one = |c: usize| {
            let change = on_grey(a, c) - on_grey(b, c);
            image.kept((0.5 + change * amount) * p[3], p[3])
        };
        [one(0), one(1), one(2), p[3]]
    })
}

/// Sobel gradient, shown dark on white.
pub(super) fn edges(image: &Image) -> Vec<[f32; 4]> {
    map(image, |x, y| {
        let p = image.at(x, y);
        let n = |dx: isize, dy: isize, c: usize| image.at(x + dx, y + dy)[c];
        let channel = |c: usize| {
            let gx = n(1, -1, c) + 2.0 * n(1, 0, c) + n(1, 1, c)
                - n(-1, -1, c)
                - 2.0 * n(-1, 0, c)
                - n(-1, 1, c);
            let gy = n(-1, 1, c) + 2.0 * n(0, 1, c) + n(1, 1, c)
                - n(-1, -1, c)
                - 2.0 * n(0, -1, c)
                - n(1, -1, c);
            (p[3] - gx.hypot(gy)).clamp(0.0, p[3])
        };
        [channel(0), channel(1), channel(2), p[3]]
    })
}

/// Darkens (or with a negative amount lightens) towards the canvas corners.
pub(super) fn vignette(image: &Image, canvas: IRect, amount: f32) -> Vec<[f32; 4]> {
    let (hw, hh) = (canvas.w as f32 / 2.0, canvas.h as f32 / 2.0);
    map(image, |x, y| {
        let p = image.at(x, y);
        let u = ((image.rect.x + x as i32) as f32 + 0.5 - hw) / hw;
        let v = ((image.rect.y + y as i32) as f32 + 0.5 - hh) / hh;
        let d = ((u * u + v * v) / 2.0).sqrt();
        let t = ((d - 0.35) / 0.65).clamp(0.0, 1.0);
        let strength = t * t * (3.0 - 2.0 * t) * amount;
        let channel = |c: usize| {
            let target = if strength >= 0.0 { 0.0 } else { p[3] };
            p[c] + (target - p[c]) * strength.abs()
        };
        [channel(0), channel(1), channel(2), p[3]]
    })
}
