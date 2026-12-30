//! Laying paint on a plane that is seen at an angle.

use super::paint::{Heal, Within};
use super::sheet::Sheet;
use crate::depth::Px;
use crate::geom::IRect;
use crate::paint::heal_shifts;
use crate::tile::Pixels;
use rayon::prelude::*;

/// How much of (`u`, `v`) is in the area, 0 to 1.
pub(super) fn inside(within: Within, u: f64, v: f64) -> f64 {
    let Some(([l, t, r, b], soft)) = within else {
        return 1.0;
    };
    let deep = (u - l).min(r - u).min(v - t).min(b - v);
    if soft <= 0.0 {
        return f64::from(u8::from(deep >= 0.0));
    }
    let x = (deep / soft + 0.5).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Where each of `rect`'s pixels lies on the sheet, for those that do.
pub(super) fn places(sheet: &Sheet, rect: IRect) -> Vec<Option<(f64, f64)>> {
    let one = |i: usize| {
        let x = f64::from(rect.x + i as i32 % rect.w) + 0.5;
        let y = f64::from(rect.y + i as i32 / rect.w) + 0.5;
        sheet.find(x, y).map(|(_, u, v)| (u, v))
    };
    (0..rect.area()).into_par_iter().map(one).collect()
}

/// The part of the picture that shows an area of the sheet.
pub(super) fn shown(sheet: &Sheet, [l, t, r, b]: [f64; 4], canvas: IRect) -> IRect {
    let mut out: Option<IRect> = None;
    for p in &sheet.panels {
        let [pl, pt, pr, pb] = p.area;
        let (l, t, r, b) = (l.max(pl), t.max(pt), r.min(pr), b.min(pb));
        if l >= r || t >= b {
            continue;
        }
        let corners: Vec<_> = [(l, t), (r, t), (r, b), (l, b)]
            .iter()
            .map(|(u, v)| p.out(*u, *v))
            .collect();
        let part = if corners.iter().all(Option::is_some) {
            let list = || corners.iter().flatten();
            let low = |f: fn(&(f64, f64)) -> f64| list().map(f).fold(f64::MAX, f64::min);
            let high = |f: fn(&(f64, f64)) -> f64| list().map(f).fold(f64::MIN, f64::max);
            let whole = |v: f64| v.clamp(-1e6, 1e6);
            IRect::from_corners(
                whole(low(|p| p.0)).floor() as i32,
                whole(low(|p| p.1)).floor() as i32,
                whole(high(|p| p.0)).ceil() as i32,
                whole(high(|p| p.1)).ceil() as i32,
            )
            .intersect(canvas)
        } else {
            canvas
        };
        if !part.is_empty() {
            out = Some(out.map_or(part, |o| o.union(part)));
        }
    }
    out.unwrap_or(IRect::new(0, 0, 0, 0))
}

/// Colors read from a picture at places between its pixels.
pub(super) fn sampled(from: &Pixels, at: &[Option<(f64, f64)>]) -> Vec<Px> {
    let list = || at.iter().flatten();
    let low = |f: fn(&(f64, f64)) -> f64| list().map(f).fold(f64::MAX, f64::min);
    let high = |f: fn(&(f64, f64)) -> f64| list().map(f).fold(f64::MIN, f64::max);
    if list().next().is_none() {
        return vec![[0.0; 4]; at.len()];
    }
    let whole = |v: f64| v.clamp(-1e6, 1e6) as i32;
    let area = IRect::from_corners(
        whole(low(|p| p.0)) - 2,
        whole(low(|p| p.1)) - 2,
        whole(high(|p| p.0)) + 3,
        whole(high(|p| p.1)) + 3,
    )
    .intersect(from.tile_bounds());
    if area.is_empty() {
        return vec![[0.0; 4]; at.len()];
    }
    let px = from.read_rect(area);
    let get = |x: i32, y: i32| -> Px {
        if !area.contains(x, y) {
            return [0.0; 4];
        }
        let p = px[(y - area.y) as usize * area.w as usize + (x - area.x) as usize];
        [p[0] * p[3], p[1] * p[3], p[2] * p[3], p[3]]
    };
    let one = |p: &Option<(f64, f64)>| {
        let Some((x, y)) = *p else {
            return [0.0; 4];
        };
        let (x, y) = (x - 0.5, y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = ((x - x0) as f32, (y - y0) as f32);
        let (x0, y0) = (x0 as i32, y0 as i32);
        let (a, b) = (get(x0, y0), get(x0 + 1, y0));
        let (c, d) = (get(x0, y0 + 1), get(x0 + 1, y0 + 1));
        std::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * fx;
            top + (c[k] + (d[k] - c[k]) * fx - top) * fy
        })
    };
    let mut out: Vec<Px> = at.par_iter().map(one).collect();
    out.par_iter_mut().for_each(|p| {
        if p[3] > 0.0 {
            (0..3).for_each(|k| p[k] /= p[3]);
        }
    });
    out
}

pub(super) fn light(c: [f32; 3]) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

/// Lays `new` over `old` where it covers, healed as asked.
pub(super) fn laid(
    old: &[Px],
    new: &[Px],
    cover: &[u8],
    w: usize,
    heal: Heal,
    much: f32,
) -> Vec<Px> {
    let h = cover.len() / w.max(1);
    let shift = (heal != Heal::Off).then(|| heal_shifts(old, new, cover, (w, h), false));
    let one = |i: usize| {
        let (a, b) = (old[i], new[i]);
        let t = f32::from(cover[i]) / 255.0 * much * b[3];
        if t <= 0.0 {
            return a;
        }
        let mut c = [b[0], b[1], b[2]];
        if let Some(s) = &shift {
            let by = if heal == Heal::Luminance {
                [light(s[i]); 3]
            } else {
                s[i]
            };
            c = std::array::from_fn(|k| (c[k] + by[k]).max(0.0));
        }
        let alpha = t + a[3] * (1.0 - t);
        let part = t / alpha.max(1e-6);
        [
            a[0] + (c[0] - a[0]) * part,
            a[1] + (c[1] - a[1]) * part,
            a[2] + (c[2] - a[2]) * part,
            alpha,
        ]
    };
    (0..cover.len()).into_par_iter().map(one).collect()
}
