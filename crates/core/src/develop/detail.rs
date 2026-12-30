//! Noise reduction, texture and sharpening: work that looks at the pixels
//! close by. Classical filters, nothing trained.

use rayon::prelude::*;

use super::area::{Field, Fit};
use super::space::{LUMA, decode, encode, luma, smooth};

type Light = [f32; 4];

/// Brightness in steps even to the eye, for each pixel.
pub fn brightness(px: &[Light], w: usize, h: usize) -> Field {
    Field::from(w, h, |i| {
        encode(luma([px[i][0], px[i][1], px[i][2]]).max(0.0))
    })
}

/// Takes out noise. `n` is the settings (see `Develop::noise`), `scale` how
/// many pixels there are to one of the full size, `more` adds to the amount
/// for each pixel (masks), in hundredths.
pub fn quiet(px: &mut [Light], w: usize, h: usize, n: &[f32; 6], scale: f32, more: Option<&[f32]>) {
    let extra = more.is_some_and(|m| m.iter().any(|v| *v > 0.0));
    if n[0] <= 0.0 && n[3] <= 0.0 && !extra {
        return;
    }
    let y = brightness(px, w, h);
    // The two ways a color can lie beside gray, in even steps too.
    let side = |k: usize| Field::from(w, h, |i| encode(px[i][k].max(0.0)) - y.v[i]);
    let (red, blue) = (side(0), side(2));
    let still = if n[0] > 0.0 || extra {
        let much = if n[0] > 0.0 { n[0] } else { 50.0 } / 100.0;
        let r = ((2.0 + 2.0 * much) * scale).round().max(1.0) as usize;
        // Detail at 100 keeps weaker edges.
        let eps = (0.012 + 0.06 * much) * (1.5 - n[1] / 100.0);
        let once = Fit::new(&y, &y, r, eps * eps).on(&y);
        Some(Fit::new(&once, &y, r, eps * eps).on(&once))
    } else {
        None
    };
    let paint = (n[3] > 0.0).then(|| {
        let much = n[3] / 100.0;
        let r = ((3.0 + 9.0 * much + n[5] / 100.0 * 6.0) * scale)
            .round()
            .max(1.0) as usize;
        let eps = 0.02 + 0.10 * much * (1.3 - n[4] / 100.0);
        let clean = |f: &Field| Fit::new(&y, f, r, eps * eps).on(&y);
        (clean(&red), clean(&blue), smooth(0.0, 0.25, much))
    });
    px.par_iter_mut().enumerate().for_each(|(i, p)| {
        let mut to = y.v[i];
        if let Some(s) = &still {
            let much = (smooth(0.0, 0.5, n[0] / 100.0) + more.map_or(0.0, |m| m[i] / 100.0))
                .clamp(0.0, 1.0);
            let gone = y.v[i] - s.v[i];
            to = s.v[i] + gone * (1.0 - much) + gone * n[2] / 100.0 * 0.35 * much;
        }
        let (mut r, mut b) = (red.v[i], blue.v[i]);
        if let Some((cr, cb, much)) = &paint {
            r += (cr.v[i] - r) * much;
            b += (cb.v[i] - b) * much;
        }
        let (lr, lb) = (decode((to + r).max(0.0)), decode((to + b).max(0.0)));
        let ly = decode(to.max(0.0));
        let lg = (ly - LUMA[0] * lr - LUMA[2] * lb) / LUMA[1];
        *p = [lr, lg.max(0.0), lb, p[3]];
    });
}

/// The fine structure between two sizes, which Texture makes stronger.
pub fn texture(y: &Field, scale: f32) -> Field {
    let (fine, broad) = (y.blur(1.2 * scale), y.blur(6.0 * scale));
    fine.with(&broad, |a, b| (a - b).clamp(-0.12, 0.12))
}

/// What sharpening adds to the brightness of each pixel. `s` is amount,
/// radius, detail and masking; `more` is added to the amount (masks).
pub fn sharpened(y: &Field, s: &[f32; 4], scale: f32, more: Option<&[f32]>) -> Option<Field> {
    let extra = more.is_some_and(|m| m.iter().any(|v| *v != 0.0));
    if s[0] <= 0.0 && !extra {
        return None;
    }
    let sigma = (s[1] * 0.8 * scale).max(0.25);
    let near = y.blur(sigma);
    let halo = 0.04 + 0.28 * s[2] / 100.0;
    let edges = (s[3] > 0.0).then(|| {
        let w = y.w;
        let steep = Field::from(w, y.h, |i| {
            let (x, row) = (i % w, i / w);
            let l = near.v[if x > 0 { i - 1 } else { i }];
            let r = near.v[if x + 1 < w { i + 1 } else { i }];
            let t = near.v[if row > 0 { i - w } else { i }];
            let b = near.v[if row + 1 < y.h { i + w } else { i }];
            (r - l).hypot(b - t)
        });
        let from = 0.002 + 0.12 * (s[3] / 100.0).powi(2) / scale.max(0.3);
        let mask = steep.mean((1.5 * scale).round().max(1.0) as usize);
        Field::from(w, y.h, |i| smooth(from * 0.6, from * 1.6, mask.v[i]))
    });
    // A reduced picture shows only a part of what fine sharpening does.
    let seen = scale.sqrt().min(1.0);
    Some(Field::from(y.w, y.h, |i| {
        let amount = (s[0] + more.map_or(0.0, |m| m[i])) / 100.0;
        let d = y.v[i] - near.v[i];
        // Strong edges get less, so that no bright line runs along them.
        let d = d / (1.0 + d.abs() / halo);
        amount * 2.4 * seen * d * edges.as_ref().map_or(1.0, |e| e.v[i])
    }))
}

/// How strongly brightness changes around each pixel, for Defringe.
pub fn steep(y: &Field, scale: f32) -> Field {
    let r = (4.0 * scale).round().max(1.0) as usize;
    let up = Field::from(y.w, y.h, |i| -y.v[i]).least(r);
    let low = y.least(r);
    up.with(&low, |a, b| -a - b)
}
