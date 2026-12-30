//! Healing, cloning and red eyes, done to the source before anything else.

use super::masks::Place;
use super::settings::{Repair, RepairKind};
use super::source::{Level, Source};
use super::weigh::{away, soft};

type Values = [f32; 4];

/// A copy of the source with the repairs done.
pub fn repaired(s: &Source, repairs: &[Repair]) -> Source {
    let (w, h) = s.size();
    let mut px = s.levels[0].px.clone();
    for r in repairs.iter().filter(|r| !r.points.is_empty()) {
        one(&mut px, w, h, r);
    }
    let mut out = Source::new(w, h, px);
    (out.as_shot, out.gain) = (s.as_shot, s.gain);
    out
}

fn line(points: &[Place], w: usize, h: usize) -> Vec<(f32, f32)> {
    let at = |p: &Place| (p[0] * w as f32, p[1] * h as f32);
    points.iter().map(at).collect()
}

fn one(px: &mut [[u16; 4]], w: usize, h: usize, r: &Repair) {
    let long = w.max(h) as f32;
    let radius = (r.size * long).max(1.0);
    let line = line(&r.points, w, h);
    let low = |f: fn(&(f32, f32)) -> f32| line.iter().map(f).fold(f32::MAX, f32::min);
    let high = |f: fn(&(f32, f32)) -> f32| line.iter().map(f).fold(0.0, f32::max);
    // Some room round it, for what the filling has to meet.
    let room = radius + 4.0;
    let x0 = (low(|p| p.0) - room).max(0.0) as usize;
    let y0 = (low(|p| p.1) - room).max(0.0) as usize;
    let x1 = ((high(|p| p.0) + room) as usize + 1).min(w);
    let y1 = ((high(|p| p.1) + room) as usize + 1).min(h);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let (bw, bh) = (x1 - x0, y1 - y0);
    let cover: Vec<f32> = (0..bw * bh)
        .map(|i| {
            let p = ((x0 + i % bw) as f32 + 0.5, (y0 + i / bw) as f32 + 0.5);
            soft(away(p, &line), radius, r.feather / 100.0)
        })
        .collect();
    let read = |px: &[[u16; 4]], x: i64, y: i64| {
        let x = x.clamp(0, w as i64 - 1) as usize;
        let y = y.clamp(0, h as i64 - 1) as usize;
        px[y * w + x].map(|v| f32::from(v) / 65535.0)
    };
    let place = |i: usize| ((x0 + i % bw) as i64, (y0 + i / bw) as i64);
    let old: Vec<Values> = (0..bw * bh)
        .map(|i| read(px, place(i).0, place(i).1))
        .collect();
    let new: Vec<Values> = if r.kind == RepairKind::RedEye {
        old.iter().map(|p| pupil(*p)).collect()
    } else {
        let from = r
            .from
            .unwrap_or_else(|| look(&|x, y| read(px, x, y), &line, radius, (w, h)));
        let (dx, dy) = (
            (from[0] * w as f32).round() as i64,
            (from[1] * h as f32).round() as i64,
        );
        let mut got: Vec<Values> = (0..bw * bh)
            .map(|i| read(px, place(i).0 + dx, place(i).1 + dy))
            .collect();
        if r.kind == RepairKind::Heal {
            let gap: Vec<Values> = old
                .iter()
                .zip(&got)
                .map(|(a, b)| std::array::from_fn(|k| a[k] - b[k]))
                .collect();
            let known: Vec<f32> = cover.iter().map(|c| f32::from(*c <= 0.0)).collect();
            let gap = spread(gap, known, bw, bh);
            for (g, d) in got.iter_mut().zip(gap) {
                (0..4).for_each(|k| g[k] += d[k]);
            }
        }
        got
    };
    for i in 0..bw * bh {
        let much = cover[i] * r.opacity / 100.0;
        if much > 0.0 {
            let (x, y) = place(i);
            px[y as usize * w + x as usize] = std::array::from_fn(|k| {
                let v = old[i][k] + (new[i][k] - old[i][k]) * much;
                (v.clamp(0.0, 1.0) * 65535.0 + 0.5) as u16
            });
        }
    }
}

/// Values are known in some places; the others get a smooth surface between.
fn spread(mut v: Vec<Values>, mut known: Vec<f32>, w: usize, h: usize) -> Vec<Values> {
    if w <= 2 && h <= 2 || known.iter().all(|k| *k >= 1.0) {
        return v;
    }
    let (sw, sh) = (w.div_ceil(2), h.div_ceil(2));
    let mut small = vec![[0.0f32; 4]; sw * sh];
    let mut seen = vec![0.0f32; sw * sh];
    for i in 0..w * h {
        let at = i / w / 2 * sw + i % w / 2;
        (0..4).for_each(|k| small[at][k] += v[i][k] * known[i]);
        seen[at] += known[i];
    }
    for (s, n) in small.iter_mut().zip(&mut seen) {
        if *n > 0.0 {
            s.iter_mut().for_each(|x| *x /= *n);
            *n = 1.0;
        }
    }
    let small = spread(small, seen, sw, sh);
    let at = |x: f32, y: f32| {
        let (x, y) = (x.clamp(0.0, sw as f32 - 1.0), y.clamp(0.0, sh as f32 - 1.0));
        let (a, b) = (x as usize, y as usize);
        let (c, d) = ((a + 1).min(sw - 1), (b + 1).min(sh - 1));
        let (fx, fy) = (x - a as f32, y - b as f32);
        let g = |x: usize, y: usize| small[y * sw + x];
        let out: Values = std::array::from_fn(|k| {
            let t = g(a, b)[k] + (g(c, b)[k] - g(a, b)[k]) * fx;
            let u = g(a, d)[k] + (g(c, d)[k] - g(a, d)[k]) * fx;
            t + (u - t) * fy
        });
        out
    };
    for i in 0..w * h {
        if known[i] < 1.0 {
            v[i] = at((i % w) as f32 / 2.0 - 0.25, (i / w) as f32 / 2.0 - 0.25);
        }
    }
    // Smoothed a little at each size, so that no steps are left.
    for _ in 0..4 {
        let old = v.clone();
        for y in 1..h.saturating_sub(1) {
            for x in 1..w.saturating_sub(1) {
                let i = y * w + x;
                if known[i] < 1.0 {
                    v[i] = std::array::from_fn(|k| {
                        (old[i - 1][k] + old[i + 1][k] + old[i - w][k] + old[i + w][k]) / 4.0
                    });
                }
            }
        }
    }
    known.clear();
    v
}

/// The way to the place nearby whose surroundings are most like the spot's.
fn look(
    read: &dyn Fn(i64, i64) -> Values,
    line: &[(f32, f32)],
    r: f32,
    (w, h): (usize, usize),
) -> Place {
    let ring: Vec<(f32, f32)> = line
        .iter()
        .step_by((line.len() / 8).max(1))
        .flat_map(|p| {
            (0..12).map(move |i| {
                let (s, c) = (i as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
                (p.0 + c * r * 1.15, p.1 + s * r * 1.15)
            })
        })
        .filter(|&p| away(p, line) > r)
        .collect();
    let mut best = ([r * 2.5 / w as f32, 0.0], f32::MAX);
    for far in [2.3f32, 3.0, 4.0, 5.5, 7.5] {
        for i in 0..16 {
            let (s, c) = ((i as f32 + far) / 16.0 * std::f32::consts::TAU).sin_cos();
            let (dx, dy) = (c * r * far, s * r * far);
            let out = |p: &(f32, f32)| {
                let (x, y) = (p.0 + dx, p.1 + dy);
                x - r < 0.0 || y - r < 0.0 || x + r > w as f32 || y + r > h as f32
            };
            if line.iter().any(out)
                || line
                    .iter()
                    .any(|p| away((p.0 + dx, p.1 + dy), line) < 2.0 * r)
            {
                continue;
            }
            let cost: f32 = ring
                .iter()
                .map(|p| {
                    let a = read(p.0 as i64, p.1 as i64);
                    let b = read((p.0 + dx) as i64, (p.1 + dy) as i64);
                    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>()
                })
                .sum::<f32>()
                * (1.0 + 0.03 * far);
            if cost < best.1 {
                best = ([dx / w as f32, dy / h as f32], cost);
            }
        }
    }
    best.0
}

/// A red pupil turned dark. The values are square roots of light.
fn pupil(p: Values) -> Values {
    let [r, g, b, a] = p;
    let other = (g + b) / 2.0;
    let red = ((r - other * 1.12) / (r + 1e-4) * 5.0).clamp(0.0, 1.0);
    let dark = g.min(b) * 0.75;
    let to = [dark, dark, dark, a];
    std::array::from_fn(|k| p[k] + (to[k] - p[k]) * red)
}

/// Where a spot that finds its own source takes from, for its mark.
pub fn found(level: &Level, r: &Repair) -> Place {
    let (w, h) = (level.w, level.h);
    let read = |x: i64, y: i64| {
        let x = x.clamp(0, w as i64 - 1) as usize;
        let y = y.clamp(0, h as i64 - 1) as usize;
        level.px[y * w + x].map(|v| f32::from(v) / 65535.0)
    };
    let radius = (r.size * w.max(h) as f32).max(1.0);
    look(&read, &line(&r.points, w, h), radius, (w, h))
}
