//! The sums of the Select and Mask workspace: the band along the edge that
//! is fitted to the picture, a color matte where the Refine Edge Brush was
//! used, and taking the background's color out of the edge. All of it is
//! classical matting. No trained model knows what hair looks like, so
//! strands of the same color as what is behind them are lost.

use super::guided::guided_filter;
use super::image::Image;
use super::refine::{Refine, finish};
use crate::depth::Px;
use crate::filter::blur::box_blur;
use crate::filter::distance::distance_to;
use crate::geom::IRect;

/// What the workspace asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fit {
    pub edge: Refine,
    /// The band narrows along crisp edges and stays wide along soft ones.
    pub smart: bool,
}

pub struct Fitted {
    pub mask: Vec<u8>,
    /// 255 where the edge was fitted to the picture.
    pub band: Vec<u8>,
}

fn smoothstep(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How soft or busy the picture is round each pixel, 0 to 1: in a window
/// `radius` wide, one crisp edge has its whole change in a pixel or two,
/// hair and blur have it everywhere.
fn softness(image: &Image, radius: usize) -> Vec<f32> {
    let (w, h) = (image.w, image.h);
    let luma = image.luma();
    let mut change = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let across = luma[y * w + (x + 1).min(w - 1)] - luma[y * w + x.saturating_sub(1)];
            let down = luma[(y + 1).min(h - 1) * w + x] - luma[y.saturating_sub(1) * w + x];
            change[i] = across.hypot(down);
        }
    }
    let mut squares: Vec<f32> = change.iter().map(|c| c * c).collect();
    box_blur(&mut change, w, h, radius);
    box_blur(&mut squares, w, h, radius);
    // The share of the window that carries the change: (Σc)² / (n·Σc²).
    change
        .iter()
        .zip(&squares)
        .map(|(mean, square)| smoothstep(0.25, 0.6, mean * mean / square.max(1e-6)))
        .collect()
}

/// Colors carried from where `weight` is to everywhere else, nearest first,
/// and whether there was any to carry.
fn carried(colors: &[[f32; 3]], weight: &[f32], w: usize, h: usize) -> Vec<Option<[f32; 3]>> {
    let mut out: Vec<Option<[f32; 3]>> = vec![None; colors.len()];
    for radius in [3, 10, 30, 90] {
        let plane = |c: usize| {
            let mut p: Vec<f32> = colors
                .iter()
                .zip(weight)
                .map(|(rgb, w)| rgb[c] * w)
                .collect();
            box_blur(&mut p, w, h, radius);
            p
        };
        let (r, g, b) = (plane(0), plane(1), plane(2));
        let mut total = weight.to_vec();
        box_blur(&mut total, w, h, radius);
        for (i, spot) in out.iter_mut().enumerate() {
            // Running sums leave a trace of rounding where there is nothing.
            if spot.is_none() && total[i] > 2e-3 {
                *spot = Some([r[i], g[i], b[i]].map(|v| v / total[i]));
            }
        }
        if out.iter().all(Option::is_some) {
            break;
        }
    }
    out
}

/// The part of `image` in `area`.
fn part(image: &Image, area: IRect) -> Image {
    let mut px = Vec::with_capacity(area.area());
    for y in area.y..area.bottom() {
        px.extend((area.x..area.right()).map(|x| image.at(x as usize, y as usize)));
    }
    Image::new(area.w as usize, area.h as usize, px)
}

/// The box round everything `brushed`.
fn around(brushed: &[u8], w: usize) -> IRect {
    let mut area = IRect::EMPTY;
    for (y, row) in brushed.chunks(w.max(1)).enumerate() {
        let first = row.iter().position(|&v| v != 0);
        let last = row.iter().rposition(|&v| v != 0);
        if let (Some(a), Some(b)) = (first, last) {
            area = area.union(IRect::new(a as i32, y as i32, (b - a) as i32 + 1, 1));
        }
    }
    area
}

/// Where the Refine Edge Brush went, each pixel is judged by its color: how
/// far it lies from the nearby background's on the way to the nearby
/// subject's.
fn color_matte(image: &Image, m: &mut [f32], brushed: &[u8]) {
    let canvas = IRect::new(0, 0, image.w as i32, image.h as i32);
    let area = around(brushed, image.w).inflate(100).intersect(canvas);
    if area.is_empty() {
        return;
    }
    let small = part(image, area);
    let (w, h) = (small.w, small.h);
    let index = |i: usize| (area.y as usize + i / w) * image.w + area.x as usize + i % w;
    let known = |i: usize, subject: bool| {
        let k = index(i);
        let sure = if subject { m[k] >= 0.9 } else { m[k] <= 0.1 };
        f32::from(u8::from(sure && brushed[k] == 0))
    };
    let colors: Vec<[f32; 3]> = (0..w * h).map(|i| small.at(i % w, i / w)).collect();
    let front: Vec<f32> = (0..w * h).map(|i| known(i, true)).collect();
    let back: Vec<f32> = (0..w * h).map(|i| known(i, false)).collect();
    let (front, back) = (
        carried(&colors, &front, w, h),
        carried(&colors, &back, w, h),
    );
    let mut alpha: Vec<f32> = (0..w * h).map(|i| m[index(i)]).collect();
    for i in 0..w * h {
        let (Some(f), Some(b), true) = (front[i], back[i], brushed[index(i)] != 0) else {
            continue;
        };
        let d = [0, 1, 2].map(|c| f[c] - b[c]);
        let length = d.iter().map(|v| v * v).sum::<f32>();
        let along: f32 = (0..3).map(|c| (colors[i][c] - b[c]) * d[c]).sum();
        let found = smoothstep(0.06, 0.94, along / length.max(1e-6));
        // Subject and background of one color say nothing about the pixel.
        let sure = smoothstep(0.002, 0.02, length);
        alpha[i] += (found - alpha[i]) * sure;
    }
    let calm = guided_filter(&small, &alpha, 1, 1e-4);
    for (i, &v) in calm.iter().enumerate() {
        let k = index(i);
        if brushed[k] != 0 {
            m[k] = v;
        }
    }
}

/// Fits the edge of `mask` to the picture. `brushed` is where the Refine
/// Edge Brush went: it is judged whatever the radius.
pub fn fit(image: &Image, mask: &[u8], brushed: &[u8], settings: Fit) -> Fitted {
    let (w, h) = (image.w, image.h);
    let edge = settings.edge;
    let mut m: Vec<f32> = mask.iter().map(|&v| f32::from(v) / 255.0).collect();
    let mut band = vec![0u8; w * h];
    color_matte(image, &mut m, brushed);
    for (b, &v) in band.iter_mut().zip(brushed) {
        *b = if v != 0 { 255 } else { 0 };
    }
    if edge.radius > 0.0 {
        let inside: Vec<bool> = mask.iter().map(|&v| v >= 128).collect();
        let outside: Vec<bool> = inside.iter().map(|&v| !v).collect();
        let to_in = distance_to(&inside, w, h);
        let to_out = distance_to(&outside, w, h);
        let window = (edge.radius.ceil() as usize).max(1);
        let fitted = guided_filter(image, &m, window, 1e-3);
        let soft = settings.smart.then(|| softness(image, window));
        for i in 0..w * h {
            let d = if inside[i] { to_out[i] } else { to_in[i] };
            let reach = match &soft {
                Some(s) => (edge.radius * s[i]).max(edge.radius.min(1.5)),
                None => edge.radius,
            };
            if d <= reach && brushed[i] == 0 {
                m[i] = fitted[i];
                band[i] = 255;
            }
        }
    }
    Fitted {
        mask: finish(m, w, h, edge),
        band,
    }
}

/// Gives half-selected pixels the color of the fully selected ones nearby,
/// so that the old background does not shine through the edge. `amount` is
/// 0 to 1. Without anything fully selected nothing changes.
pub fn decontaminate(px: &mut [Px], mask: &[u8], w: usize, h: usize, amount: f32) {
    let colors: Vec<[f32; 3]> = px.iter().map(|p| [p[0], p[1], p[2]]).collect();
    let sure: Vec<f32> = px
        .iter()
        .zip(mask)
        .map(|(p, &m)| f32::from(u8::from(m >= 250 && p[3] >= 0.98)))
        .collect();
    let front = carried(&colors, &sure, w, h);
    for (i, p) in px.iter_mut().enumerate() {
        let (m, Some(f)) = (mask[i], front[i]) else {
            continue;
        };
        if m == 0 || m >= 250 {
            continue;
        }
        let share = amount.clamp(0.0, 1.0) * (2.0 - f32::from(m) / 127.5).min(1.0);
        for c in 0..3 {
            p[c] += (f[c] - p[c]) * share;
        }
    }
}
