//! Making what a four-sided shape holds straight: pixels, masks and points.

use crate::doc::{Artboard, PenPath, ShapeSpec};
use crate::geom::IRect;
use crate::tile::Plane;
use crate::vector::path_of_shape;
use crate::vector::path_ops::kind_of;
use rayon::prelude::*;

/// From the result to the picture, and the size and care it is drawn with.
pub(super) struct Straight {
    /// Result to picture, and picture to result.
    pub(super) from: [f64; 9],
    pub(super) to: [f64; 9],
    pub(super) size: (i32, i32),
    pub(super) canvas: IRect,
    /// Samples along each side of a pixel.
    pub(super) sub: usize,
}

pub(super) fn apply(m: &[f64; 9], x: f64, y: f64) -> (f64, f64, f64) {
    let z = m[6] * x + m[7] * y + m[8];
    (
        (m[0] * x + m[1] * y + m[2]) / z,
        (m[3] * x + m[4] * y + m[5]) / z,
        z,
    )
}

/// The value between the four pixels round a place; beyond the edge of what
/// there is, the nearest one.
pub(super) fn between<const N: usize>(have: &[[f32; N]], r: IRect, u: f64, v: f64) -> [f32; N] {
    let (x, y) = (u - f64::from(r.x) - 0.5, v - f64::from(r.y) - 0.5);
    let (fx, fy) = ((x - x.floor()) as f32, (y - y.floor()) as f32);
    let (x, y) = (x.floor() as i32, y.floor() as i32);
    let at = |x: i32, y: i32| {
        let (x, y) = (x.clamp(0, r.w - 1), y.clamp(0, r.h - 1));
        &have[(y * r.w + x) as usize]
    };
    let (a, b, c, d) = (at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1));
    std::array::from_fn(|k| {
        let top = a[k] + (b[k] - a[k]) * fx;
        let low = c[k] + (d[k] - c[k]) * fx;
        top + (low - top) * fy
    })
}

impl Straight {
    /// The part of the picture that the result shows.
    pub(super) fn reach(&self) -> IRect {
        let (w, h) = (f64::from(self.size.0), f64::from(self.size.1));
        let all = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(x, y)| apply(&self.from, x, y));
        let low = |f: fn(&(f64, f64, f64)) -> f64| all.iter().map(f).fold(f64::MAX, f64::min);
        let high = |f: fn(&(f64, f64, f64)) -> f64| all.iter().map(f).fold(f64::MIN, f64::max);
        IRect::from_corners(
            low(|p| p.0).floor() as i32 - 2,
            low(|p| p.1).floor() as i32 - 2,
            high(|p| p.0).ceil() as i32 + 2,
            high(|p| p.1).ceil() as i32 + 2,
        )
        .intersect(self.canvas)
    }

    /// The straight picture of `have`, which covers `r`. What lies outside
    /// the canvas is `none`.
    pub(super) fn draw<const N: usize>(
        &self,
        have: &[[f32; N]],
        r: IRect,
        none: [f32; N],
    ) -> Vec<[f32; N]> {
        let (cw, ch) = (f64::from(self.canvas.w), f64::from(self.canvas.h));
        let n = self.sub as f64;
        let one = |x: usize, y: usize| {
            let mut sum = [0.0f32; N];
            for i in 0..self.sub * self.sub {
                let px = x as f64 + ((i % self.sub) as f64 + 0.5) / n;
                let py = y as f64 + ((i / self.sub) as f64 + 0.5) / n;
                let (u, v, _) = apply(&self.from, px, py);
                let p = if u < 0.0 || v < 0.0 || u > cw || v > ch {
                    none
                } else {
                    between(have, r, u, v)
                };
                sum.iter_mut().zip(p).for_each(|(s, p)| *s += p);
            }
            sum.map(|v| v / (n * n) as f32)
        };
        let (w, h) = (self.size.0 as usize, self.size.1 as usize);
        let row = |y: usize| (0..w).map(move |x| (x, y));
        (0..h)
            .into_par_iter()
            .flat_map_iter(|y| row(y).map(|(x, y)| one(x, y)).collect::<Vec<_>>())
            .collect()
    }

    pub(super) fn whole(&self) -> IRect {
        IRect::new(0, 0, self.size.0, self.size.1)
    }

    /// A mask, which lies `by` pixels from the corner of the picture.
    pub(super) fn mask(&self, plane: &Plane<u8>, by: (i32, i32)) -> Plane<u8> {
        let fill = plane.fill();
        let mut out = Plane::new(fill);
        let r = self.reach();
        if r.is_empty() || plane.content_bounds().is_empty() {
            return out;
        }
        let have: Vec<[f32; 1]> = plane
            .read_rect(r.translate(-by.0, -by.1))
            .iter()
            .map(|v| [f32::from(*v)])
            .collect();
        let made = self.draw(&have, r, [f32::from(fill)]);
        let values: Vec<u8> = made.iter().map(|v| v[0].round() as u8).collect();
        out.write_rect(self.whole(), &values);
        out
    }

    /// Where a point of the picture lands; `None` for one behind the eye.
    pub(super) fn point(&self, p: [f32; 2]) -> Option<[f32; 2]> {
        let (x, y, z) = apply(&self.to, f64::from(p[0]), f64::from(p[1]));
        let middle = apply(
            &self.to,
            f64::from(self.canvas.w) / 2.0,
            f64::from(self.canvas.h) / 2.0,
        );
        let far = 20.0 * f64::from(self.size.0.max(self.size.1));
        let fine = z * middle.2 > 0.0 && x.abs() < far && y.abs() < far;
        fine.then_some([x as f32, y as f32])
    }

    pub(super) fn path(&self, path: &PenPath) -> Option<PenPath> {
        let mut out = path.clone();
        let points = path.subpaths.iter().flat_map(|s| &s.anchors);
        let all = points.flat_map(|a| [a.point, a.before, a.after]);
        for p in all {
            self.point(p)?;
        }
        out.map(|p| self.point(p).unwrap_or(p));
        Some(out)
    }

    /// An artboard stays upright: the box round where its corners land.
    pub(super) fn board(&self, mut b: Artboard) -> Artboard {
        let r = b.rect();
        let all = [
            [r.x, r.y],
            [r.right(), r.y],
            [r.right(), r.bottom()],
            [r.x, r.bottom()],
        ];
        let all: Option<Vec<_>> = all
            .iter()
            .map(|c| self.point(c.map(|v| v as f32)))
            .collect();
        if let Some(all) = all {
            let to = all.iter().fold(IRect::EMPTY, |r, p| {
                r.union(IRect::new(p[0].round() as i32, p[1].round() as i32, 1, 1))
            });
            (b.x, b.y) = (to.x, to.y);
            (b.w, b.h) = (to.w.max(2) as u32 - 1, to.h.max(2) as u32 - 1);
        }
        b
    }

    /// The shape made straight, as a path of its own.
    pub(super) fn shape(&self, spec: &ShapeSpec, offset: (i32, i32)) -> Option<ShapeSpec> {
        let path = self.path(&path_of_shape(spec, offset, ""))?;
        Some(ShapeSpec {
            kind: kind_of(&path),
            transform: crate::doc::IDENTITY,
            ..spec.clone()
        })
    }
}
