//! Blur along drawn paths, and round a middle, as a slow shutter makes it.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use super::blurs::Spot;
use crate::filter::Image;
use crate::filter::fx::util::{bilinear, map};

/// A drawn path that the picture seems to move along.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub points: Vec<Spot>,
    /// How far things move at its first and at its last point, in pixels.
    pub speed: (f32, f32),
    /// How much the trail thins out towards its ends, 0 to 1.
    pub taper: f32,
    /// The trail lies on both sides of a pixel instead of behind it.
    pub centered: bool,
}

/// Flashes during the movement.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Strobe {
    pub strength: f32,
    pub flashes: u32,
}

impl Default for Strobe {
    fn default() -> Self {
        Self {
            strength: 0.0,
            flashes: 1,
        }
    }
}

impl Strobe {
    /// How much the moment `t` (0 to 1) counts.
    pub(super) fn weight(&self, t: f32) -> f32 {
        if self.strength <= 0.0 {
            return 1.0;
        }
        let n = self.flashes.clamp(1, 100) as f32;
        let off = ((t * n).fract() - 0.5).abs() * 2.0;
        let flash = (1.0 - off * 6.0).max(0.0) * 6.0;
        1.0 - self.strength.min(1.0) * (1.0 - flash)
    }
}

/// The curve through the points, as short straight pieces.
pub fn curve(points: &[Spot]) -> Vec<Spot> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let at = |i: isize| points[i.clamp(0, n as isize - 1) as usize];
    let mut out = Vec::new();
    for i in 0..n as isize - 1 {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for s in 0..16 {
            let t = s as f32 / 16.0;
            // Catmull and Rom's spline.
            let one = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            };
            out.push((one(a.0, b.0, c.0, d.0), one(a.1, b.1, c.1, d.1)));
        }
    }
    out.push(points[n - 1]);
    out
}

impl Track {
    pub fn moves(&self) -> bool {
        self.points.len() > 1 && self.speed.0.max(self.speed.1) > 0.3
    }

    pub(super) fn scale(&mut self, by: f32) {
        for p in &mut self.points {
            *p = (p.0 * by, p.1 * by);
        }
        self.speed = (self.speed.0 * by, self.speed.1 * by);
    }
}

/// One track, ready to be asked.
struct Way<'a> {
    track: &'a Track,
    /// Each piece: its start, its end, and how far along it lies.
    pieces: Vec<(Spot, Spot, f32, f32)>,
}

impl<'a> Way<'a> {
    fn new(track: &'a Track) -> Self {
        let line = curve(&track.points);
        let long = |a: Spot, b: Spot| (b.0 - a.0).hypot(b.1 - a.1);
        let total: f32 = line.windows(2).map(|p| long(p[0], p[1])).sum();
        let mut from = 0.0;
        let pieces = line
            .windows(2)
            .map(|p| {
                let to = from + long(p[0], p[1]) / total.max(1e-3);
                let piece = (p[0], p[1], from, to);
                from = to;
                piece
            })
            .collect();
        Self { track, pieces }
    }

    /// The square of the distance to the nearest point, and the movement
    /// there.
    fn near(&self, p: Spot) -> (f32, Spot) {
        let mut best = (f32::MAX, (0.0, 0.0));
        for (a, b, s, e) in &self.pieces {
            let d = (b.0 - a.0, b.1 - a.1);
            let long = (d.0 * d.0 + d.1 * d.1).max(1e-6);
            let t = (((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / long).clamp(0.0, 1.0);
            let far = (a.0 + d.0 * t - p.0).powi(2) + (a.1 + d.1 * t - p.1).powi(2);
            if far < best.0 {
                let place = s + (e - s) * t;
                let speed = self.track.speed.0 * (1.0 - place) + self.track.speed.1 * place;
                let by = speed / long.sqrt();
                best = (far, (d.0 * by, d.1 * by));
            }
        }
        best
    }
}

/// The movement is worked out for every so many pixels.
const CELL: usize = 8;

/// The movement at every pixel, from a coarse grid.
struct Flow {
    cols: usize,
    rows: usize,
    grid: Vec<Spot>,
}

impl Flow {
    fn new(image: &Image, ways: &[Way]) -> Self {
        let (w, h) = (image.width, image.data.len() / image.width);
        let (cols, rows) = (w / CELL + 2, h / CELL + 2);
        let grid = (0..cols * rows)
            .into_par_iter()
            .map(|i| {
                let p = (
                    image.rect.x as f32 + (i % cols * CELL) as f32,
                    image.rect.y as f32 + (i / cols * CELL) as f32,
                );
                let (mut sum, mut all) = ((0.0, 0.0), 0.0);
                for way in ways {
                    let (far, by) = way.near(p);
                    let w = 1.0 / (far + 16.0);
                    sum = (sum.0 + by.0 * w, sum.1 + by.1 * w);
                    all += w;
                }
                (sum.0 / all, sum.1 / all)
            })
            .collect();
        Self { cols, rows, grid }
    }

    fn at(&self, x: f32, y: f32) -> Spot {
        let (x, y) = (
            (x / CELL as f32).clamp(0.0, self.cols as f32 - 1.001),
            (y / CELL as f32).clamp(0.0, self.rows as f32 - 1.001),
        );
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let g = |i: usize, j: usize| self.grid[j * self.cols + i];
        let mix = |a: Spot, b: Spot, t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        mix(
            mix(g(i, j), g(i + 1, j), fx),
            mix(g(i, j + 1), g(i + 1, j + 1), fx),
            fy,
        )
    }
}

/// Every pixel spread along the paths near it, and how far each one went.
pub(super) fn along(image: &Image, tracks: &[Track], strobe: &Strobe) -> (Vec<[f32; 4]>, Vec<f32>) {
    let some: Vec<&Track> = tracks.iter().filter(|t| t.points.len() > 1).collect();
    let ways: Vec<Way> = some.iter().map(|t| Way::new(t)).collect();
    let flow = Flow::new(image, &ways);
    let count = some.len().max(1) as f32;
    let taper = some.iter().map(|t| t.taper).sum::<f32>() / count;
    let start = if some.iter().any(|t| t.centered) {
        0.5
    } else {
        0.0
    };
    let out = map(image, |x, y| {
        let here = (x as f32, y as f32);
        let long = {
            let v = flow.at(here.0, here.1);
            v.0.hypot(v.1)
        };
        if long < 0.5 {
            return image.at(x, y);
        }
        let n = (long / 1.5).ceil().clamp(9.0, 96.0) as i32;
        let step = 1.0 / n as f32;
        let mut sum = [0.0f32; 4];
        let mut all = 0.0;
        let mut add = |p: Spot, t: f32| {
            // t runs from 0 to 1 over the whole trail.
            let ends = 1.0 - taper * (2.0 * t - 1.0).abs();
            let w = ends.max(0.0) * strobe.weight(t) + 1e-5;
            let c = bilinear(image, p.0, p.1);
            sum.iter_mut().zip(c).for_each(|(s, v)| *s += v * w);
            all += w;
        };
        add(here, start);
        // Forwards along the movement, then back.
        for (way, share) in [(1.0f32, 1.0 - start), (-1.0, start)] {
            let mut p = here;
            for i in 1..=(n as f32 * share).round() as i32 {
                let v = flow.at(p.0, p.1);
                p = (p.0 + v.0 * step * way, p.1 + v.1 * step * way);
                add(p, start + way * i as f32 * step);
            }
        }
        sum.map(|s| s / all)
    });
    let w = image.width;
    let far = (0..image.data.len()).into_par_iter().map(|i| {
        let v = flow.at((i % w) as f32, (i / w) as f32);
        v.0.hypot(v.1)
    });
    (out, far.collect())
}
