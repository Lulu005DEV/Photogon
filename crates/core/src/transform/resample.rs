//! Resampling of premultiplied images: the reading kernels, and affine
//! resampling by inverse mapping.

use kurbo::{Affine, Point, Rect};
use rayon::prelude::*;

use super::kernel::{self, Kernel};
use crate::geom::IRect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    /// For live previews: smooth while the result is small enough to keep up,
    /// the nearest pixel beyond that.
    Preview,
    /// Bilinear, few samples: what a small preview uses.
    Draft,
    /// Nearest pixel at full size: hard edges, no smoothing.
    Nearest,
    /// Bilinear with supersampling.
    Final,
    /// Bicubic (Catmull-Rom, kept inside the range of its neighbours) with
    /// supersampling.
    Bicubic,
    /// Bicubic, softer when the picture grows and crisper when it shrinks.
    Automatic,
    /// Image Size: along the sides only, with a kernel that widens when the
    /// picture gets smaller.
    Scale(Kernel),
}

/// Previews with more pixels than this are not smoothed.
const SMOOTH_PREVIEW: usize = 6_000_000;

impl Quality {
    /// The way to do it for this result: `stretch` is how many source pixels
    /// one new pixel spans, and `area` how many there are to make.
    pub(super) fn settled(self, stretch: f64, area: usize) -> Self {
        match self {
            Self::Preview if area <= SMOOTH_PREVIEW => Self::Draft,
            Self::Automatic if stretch < 0.999 => Self::Scale(Kernel::Smoother),
            Self::Automatic if stretch > 1.001 => Self::Scale(Kernel::Sharper),
            Self::Automatic => Self::Bicubic,
            other => other,
        }
    }
}

/// Largest result a resample will produce, in pixels.
pub(super) const MAX_AREA: usize = 120_000_000;

/// The whole-pixel rectangle that `rect` lands in under `map`.
pub fn mapped_rect(rect: IRect, map: Affine) -> IRect {
    let r = Rect::new(
        f64::from(rect.x),
        f64::from(rect.y),
        f64::from(rect.right()),
        f64::from(rect.bottom()),
    );
    let out = map.transform_rect_bbox(r);
    // Tolerate rounding noise so exact transforms do not gain a pixel.
    IRect::from_corners(
        (out.x0 + 1e-6).floor() as i32,
        (out.y0 + 1e-6).floor() as i32,
        (out.x1 - 1e-6).ceil() as i32,
        (out.y1 - 1e-6).ceil() as i32,
    )
}

/// True when every pixel maps exactly onto a pixel.
fn is_exact(map: Affine) -> bool {
    let c = map.as_coeffs();
    let whole = |v: f64| (v - v.round()).abs() < 1e-9;
    c.iter().all(|&v| whole(v)) && (map.determinant().abs() - 1.0).abs() < 1e-9
}

/// Catmull-Rom weights for the four pixels around a position.
fn cubic(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        0.5 * (-t3 + 2.0 * t2 - t),
        0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
        0.5 * (-3.0 * t3 + 4.0 * t2 + t),
        0.5 * (t3 - t2),
    ]
}

/// Reads an image at any position, with the kernel `quality` asks for.
pub(super) struct Sampler<'a, const N: usize> {
    pub src: &'a [[f32; N]],
    pub from: IRect,
    pub quality: Quality,
}

impl<const N: usize> Sampler<'_, N> {
    fn fetch(&self, x: i32, y: i32) -> [f32; N] {
        let x = x.clamp(0, self.from.w - 1) as usize;
        let y = y.clamp(0, self.from.h - 1) as usize;
        self.src[y * self.from.w as usize + x]
    }

    /// The value at a canvas position; nothing outside the source.
    pub fn at(&self, p: Point) -> [f32; N] {
        let (u, v) = (p.x - f64::from(self.from.x), p.y - f64::from(self.from.y));
        if u < 0.0 || v < 0.0 || u >= f64::from(self.from.w) || v >= f64::from(self.from.h) {
            return [0.0; N];
        }
        if matches!(self.quality, Quality::Preview | Quality::Nearest) {
            return self.fetch(u as i32, v as i32);
        }
        let (u, v) = (u - 0.5, v - 0.5);
        let (x, y) = (u.floor() as i32, v.floor() as i32);
        let (fx, fy) = ((u - u.floor()) as f32, (v - v.floor()) as f32);
        if matches!(self.quality, Quality::Bicubic | Quality::Scale(_)) {
            return self.bicubic(x, y, fx, fy);
        }
        let (a, b) = (self.fetch(x, y), self.fetch(x + 1, y));
        let (c, d) = (self.fetch(x, y + 1), self.fetch(x + 1, y + 1));
        std::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * fx;
            let bottom = c[i] + (d[i] - c[i]) * fx;
            top + (bottom - top) * fy
        })
    }

    fn bicubic(&self, x: i32, y: i32, fx: f32, fy: f32) -> [f32; N] {
        let (wx, wy) = (cubic(fx), cubic(fy));
        let mut sum = [0.0f32; N];
        let mut low = [f32::MAX; N];
        let mut high = [f32::MIN; N];
        for (j, wy) in wy.iter().enumerate() {
            for (i, wx) in wx.iter().enumerate() {
                let p = self.fetch(x + i as i32 - 1, y + j as i32 - 1);
                for k in 0..N {
                    sum[k] += p[k] * wx * wy;
                    if (1..=2).contains(&i) && (1..=2).contains(&j) {
                        low[k] = low[k].min(p[k]);
                        high[k] = high[k].max(p[k]);
                    }
                }
            }
        }
        // No ringing: never outside the four pixels nearest the position.
        std::array::from_fn(|k| sum[k].clamp(low[k], high[k]))
    }
}

/// How many samples per pixel along each side give clean edges.
pub(super) fn samples_for(quality: Quality, stretch: f64, exact: bool) -> u32 {
    match quality {
        Quality::Preview | Quality::Nearest => 1,
        _ if exact => 1,
        Quality::Draft => (stretch - 0.01).ceil().clamp(1.0, 2.0) as u32,
        _ => (stretch - 0.01).ceil().clamp(2.0, 6.0) as u32,
    }
}

/// `src` covers `from`; `map` sends source coordinates to destination ones.
pub fn resample<const N: usize>(
    src: &[[f32; N]],
    from: IRect,
    map: Affine,
    quality: Quality,
) -> (IRect, Vec<[f32; N]>) {
    let to = mapped_rect(from, map);
    if from.is_empty() || to.is_empty() || to.area() > MAX_AREA || map.determinant().abs() < 1e-9 {
        return (IRect::EMPTY, Vec::new());
    }
    let inverse = map.inverse();
    let c = inverse.as_coeffs();
    let stretch = c[0].hypot(c[1]).max(c[2].hypot(c[3]));
    let quality = quality.settled(stretch, to.area());
    if let Quality::Scale(kernel) = quality
        && kernel::upright(map).is_some()
        && !is_exact(map)
    {
        return kernel::scale(src, from, map, kernel);
    }
    let samples = samples_for(quality, stretch, is_exact(map));
    let sampler = Sampler { src, from, quality };
    let step = 1.0 / f64::from(samples);
    let mut out = vec![[0.0; N]; to.area()];
    out.par_chunks_mut(to.w as usize)
        .enumerate()
        .for_each(|(row, line)| {
            for (col, slot) in line.iter_mut().enumerate() {
                let mut sum = [0.0f32; N];
                for j in 0..samples {
                    for i in 0..samples {
                        let x = f64::from(to.x) + col as f64 + (f64::from(i) + 0.5) * step;
                        let y = f64::from(to.y) + row as f64 + (f64::from(j) + 0.5) * step;
                        let value = sampler.at(inverse * Point::new(x, y));
                        sum.iter_mut().zip(value).for_each(|(s, v)| *s += v);
                    }
                }
                let count = (samples * samples) as f32;
                *slot = sum.map(|s| s / count);
            }
        });
    (to, out)
}
