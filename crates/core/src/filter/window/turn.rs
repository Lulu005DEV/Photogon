//! Blur round a middle.

use super::blurs::Spot;
use super::sweep::Strobe;
use crate::filter::Image;
use crate::filter::fx::util::{bilinear, map};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Round a middle, inside an ellipse.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spin {
    pub at: Spot,
    pub radius: (f32, f32),
    pub angle: f32,
    /// How far out, as a share of the radius, the blur begins to fade.
    pub inner: f32,
    /// How far things turn, in radians.
    pub turn: f32,
}

/// Every pixel turned round the middles it lies near, and how far.
pub(super) fn turned(image: &Image, spins: &[Spin], strobe: &Strobe) -> (Vec<[f32; 4]>, Vec<f32>) {
    let mut now = Image {
        rect: image.rect,
        width: image.width,
        height: image.height,
        open: image.open,
        data: image.data.clone(),
    };
    let mut far = vec![0.0f32; image.data.len()];
    let origin = (image.rect.x as f32 + 0.5, image.rect.y as f32 + 0.5);
    for s in spins.iter().filter(|s| s.turn > 0.0) {
        let (sin, cos) = s.angle.sin_cos();
        let (rx, ry) = (s.radius.0.max(1.0), s.radius.1.max(1.0));
        // Turning happens in the ellipse's own circle.
        let into = |p: Spot| {
            let (dx, dy) = (p.0 - s.at.0, p.1 - s.at.1);
            ((dx * cos + dy * sin) / rx, (dy * cos - dx * sin) / ry)
        };
        let back = |q: Spot| {
            let (u, v) = (q.0 * rx, q.1 * ry);
            (s.at.0 + u * cos - v * sin, s.at.1 + u * sin + v * cos)
        };
        let much = |q: Spot| {
            let inner = s.inner.clamp(0.0, 0.99);
            let t = ((1.0 - q.0.hypot(q.1)) / (1.0 - inner)).clamp(0.0, 1.0);
            s.turn * t * t * (3.0 - 2.0 * t)
        };
        let made = map(&now, |x, y| {
            let q = into((origin.0 + x as f32, origin.1 + y as f32));
            let turn = much(q);
            let long = turn * q.0.hypot(q.1) * rx.max(ry);
            if long < 0.5 {
                return now.at(x, y);
            }
            let n = (long / 1.5).ceil().clamp(9.0, 128.0) as i32;
            let (mut sum, mut all) = ([0.0f32; 4], 0.0);
            for i in 0..n {
                let t = (i as f32 + 0.5) / n as f32;
                let (sin, cos) = (turn * (t - 0.5)).sin_cos();
                let p = back((q.0 * cos - q.1 * sin, q.0 * sin + q.1 * cos));
                let c = bilinear(&now, p.0 - origin.0, p.1 - origin.1);
                let w = strobe.weight(t) + 1e-5;
                sum.iter_mut().zip(c).for_each(|(s, v)| *s += v * w);
                all += w;
            }
            sum.map(|v| v / all)
        });
        let w = image.width;
        far.par_iter_mut().enumerate().for_each(|(i, f)| {
            let p = (origin.0 + (i % w) as f32, origin.1 + (i / w) as f32);
            let q = into(p);
            *f = f.max(much(q) * q.0.hypot(q.1) * rx.max(ry));
        });
        now.data = made;
    }
    (now.data, far)
}
