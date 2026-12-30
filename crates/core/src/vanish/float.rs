//! A picture lying on the sheet: pasted, or lifted off it, moved, turned,
//! made larger and laid down again.

use std::sync::Arc;

use rayon::prelude::*;

use super::lay::{inside, laid, places, sampled, shown};
use super::paint::Heal;
use super::sheet::Sheet;
use crate::depth::Px;
use crate::geom::IRect;
use crate::tile::Pixels;

/// Straight colors, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub px: Vec<Px>,
}

#[derive(Clone, Debug)]
pub struct Float {
    pub picture: Arc<Picture>,
    /// Its middle and size on the sheet.
    pub center: (f64, f64),
    pub size: (f64, f64),
    /// Degrees, clockwise.
    pub angle: f64,
    pub flip: [bool; 2],
    /// The width of its soft edge on the sheet.
    pub feather: f64,
    pub opacity: f32,
    pub heal: Heal,
}

/// The largest side of a lifted picture.
const MOST: f64 = 4096.0;

/// Copies an area of the sheet off the picture.
pub fn lift(from: &Pixels, sheet: &Sheet, [l, t, r, b]: [f64; 4]) -> Option<Picture> {
    let (wide, tall) = (r - l, b - t);
    if wide <= 0.0 || tall <= 0.0 {
        return None;
    }
    // As fine as where it is seen largest.
    let points = [(l, t), (r, t), (r, b), (l, b)];
    let fine = points.iter().map(|p| sheet.scale(p.0, p.1));
    let fine = fine.fold(0.0f64, f64::max).max(1e-3);
    let fine = fine.min(MOST / wide.max(tall));
    let (w, h) = (
        (wide * fine).round().max(1.0) as usize,
        (tall * fine).round().max(1.0) as usize,
    );
    let at = |i: usize| {
        let u = l + ((i % w) as f64 + 0.5) / w as f64 * wide;
        let v = t + ((i / w) as f64 + 0.5) / h as f64 * tall;
        sheet.out(u, v)
    };
    let at: Vec<_> = (0..w * h).into_par_iter().map(at).collect();
    Some(Picture {
        w,
        h,
        px: sampled(from, &at),
    })
}

impl Float {
    /// The picture with its middle at (`u`, `v`), `wide` units across.
    pub fn new(picture: Arc<Picture>, center: (f64, f64), wide: f64) -> Self {
        let tall = wide * picture.h as f64 / picture.w.max(1) as f64;
        Self {
            picture,
            center,
            size: (wide, tall),
            angle: 0.0,
            flip: [false; 2],
            feather: 0.0,
            opacity: 1.0,
            heal: Heal::Off,
        }
    }

    /// Where on the sheet a place of the picture is, both from 0 to 1.
    pub fn place(&self, s: f64, t: f64) -> (f64, f64) {
        let (x, y) = ((s - 0.5) * self.size.0, (t - 0.5) * self.size.1);
        let (sin, cos) = self.angle.to_radians().sin_cos();
        (
            self.center.0 + x * cos - y * sin,
            self.center.1 + x * sin + y * cos,
        )
    }

    /// The other way: 0 to 1 across and down the frame.
    pub fn frame(&self, u: f64, v: f64) -> (f64, f64) {
        let (dx, dy) = (u - self.center.0, v - self.center.1);
        let (sin, cos) = self.angle.to_radians().sin_cos();
        (
            (dx * cos + dy * sin) / self.size.0 + 0.5,
            (-dx * sin + dy * cos) / self.size.1 + 0.5,
        )
    }

    /// Where in the picture a place of the frame looks.
    pub fn look(&self, s: f64, t: f64) -> (f64, f64) {
        let turn = |v: f64, on: bool| if on { 1.0 - v } else { v };
        (turn(s, self.flip[0]), turn(t, self.flip[1]))
    }

    /// Lays it down on the layer.
    pub fn lay(&self, layer: &mut Pixels, sheet: &Sheet, canvas: IRect) {
        let corners =
            [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|c| self.place(c.0, c.1));
        let fold = |f: fn(&(f64, f64)) -> f64| {
            corners
                .iter()
                .map(f)
                .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)))
        };
        let ((l, r), (t, b)) = (fold(|c| c.0), fold(|c| c.1));
        let half = self.feather / 2.0;
        let area = [l - half, t - half, r + half, b + half];
        let rect = shown(sheet, area, canvas).inflate(1).intersect(canvas);
        if rect.is_empty() {
            return;
        }
        let levels = levels(&self.picture);
        let places = places(sheet, rect);
        let size = [0.0, 0.0, self.size.0, self.size.1];
        let one = |p: &Option<(f64, f64)>| {
            let Some((u, v)) = *p else {
                return ([0.0; 4], 0u8);
            };
            let (s, t) = self.frame(u, v);
            let (x, y) = (s * self.size.0, t * self.size.1);
            let much = inside(Some((size, self.feather)), x, y);
            if much <= 0.0 && self.heal == Heal::Off {
                return ([0.0; 4], 0);
            }
            // Pixels of the picture to one on the screen.
            let own = self.picture.w as f64 / self.size.0 / sheet.scale(u, v).max(1e-6);
            let (s, t) = self.look(s, t);
            let color = read(&levels, s, t, own);
            (color, (much * 255.0 + 0.5) as u8)
        };
        let (new, cover): (Vec<Px>, Vec<u8>) = places.par_iter().map(one).unzip();
        let old = layer.read_rect(rect);
        let w = rect.w as usize;
        layer.write_rect(rect, &laid(&old, &new, &cover, w, self.heal, self.opacity));
    }
}

/// The picture and smaller copies of it, each half the size of the last,
/// multiplied by their opacity.
fn levels(p: &Picture) -> Vec<Picture> {
    let first =
        p.px.iter()
            .map(|c| [c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]]);
    let mut out = vec![Picture {
        w: p.w,
        h: p.h,
        px: first.collect(),
    }];
    while let Some(last) = out.last().filter(|l| l.w.min(l.h) > 2 && out.len() < 12) {
        let (w, h) = (last.w.div_ceil(2), last.h.div_ceil(2));
        let one = |i: usize| {
            let (x, y) = (i % w * 2, i / w * 2);
            let (x1, y1) = ((x + 1).min(last.w - 1), (y + 1).min(last.h - 1));
            let at = |x: usize, y: usize| last.px[y * last.w + x];
            let (a, b, c, d) = (at(x, y), at(x1, y), at(x, y1), at(x1, y1));
            std::array::from_fn(|k| (a[k] + b[k] + c[k] + d[k]) / 4.0)
        };
        let px = (0..w * h).into_par_iter().map(one).collect();
        out.push(Picture { w, h, px });
    }
    out
}

/// The straight color at a place from 0 to 1, from the copy that is as fine
/// as is needed. Beyond the edge the edge goes on.
fn read(levels: &[Picture], s: f64, t: f64, own: f64) -> Px {
    let level = own.max(1.0).log2();
    let at = |k: usize| -> Px {
        let p = &levels[k.min(levels.len() - 1)];
        let (x, y) = (s * p.w as f64 - 0.5, t * p.h as f64 - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = ((x - x0) as f32, (y - y0) as f32);
        let get = |x: f64, y: f64| {
            let x = x.clamp(0.0, p.w as f64 - 1.0) as usize;
            let y = y.clamp(0.0, p.h as f64 - 1.0) as usize;
            p.px[y * p.w + x]
        };
        let (a, b) = (get(x0, y0), get(x0 + 1.0, y0));
        let (c, d) = (get(x0, y0 + 1.0), get(x0 + 1.0, y0 + 1.0));
        std::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * fx;
            top + (c[k] + (d[k] - c[k]) * fx - top) * fy
        })
    };
    let (k, part) = (level.floor() as usize, level.fract() as f32);
    let (a, b) = (at(k), at(k + 1));
    let c: Px = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part);
    if c[3] > 0.0 {
        [c[0] / c[3], c[1] / c[3], c[2] / c[3], c[3]]
    } else {
        [0.0; 4]
    }
}
