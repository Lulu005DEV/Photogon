//! HDR Toning: brightness is taken apart into broad light and fine detail,
//! and only the light is squeezed. The light is smoothed by a guided filter
//! (K. He and others, "Guided image filtering", 2010), which stops at strong
//! edges: a plain blur would leave a dark ring around a bright sun.

use rayon::prelude::*;

use super::Values;
use super::tone::{lum3, pack, straight};
use super::util::map;
use crate::filter::Image;
use crate::filter::blur::box_blur;

/// Differences in brightness below this many powers of e are detail.
const DETAIL: f32 = 0.45;

/// `plane` without its fine detail, its strong edges kept.
fn broad(plane: &[f32], (w, h): (usize, usize), radius: usize) -> Vec<f32> {
    let mean = |mut p: Vec<f32>| {
        box_blur(&mut p, w, h, radius);
        p
    };
    let (middle, square) = (
        mean(plane.to_vec()),
        mean(plane.par_iter().map(|v| v * v).collect()),
    );
    // How much of a place is edge, and what it is without.
    let edge: Vec<f32> = middle
        .par_iter()
        .zip(&square)
        .map(|(m, s)| {
            let spread = (s - m * m).max(0.0);
            spread / (spread + DETAIL * DETAIL)
        })
        .collect();
    let level = middle.par_iter().zip(&edge).map(|(m, e)| m * (1.0 - e));
    let (level, edge) = (mean(level.collect()), mean(edge));
    let both = plane.par_iter().zip(&edge).zip(&level);
    both.map(|((v, e), l)| v * e + l).collect()
}

pub(super) fn hdr(image: &Image, v: &Values) -> Vec<[f32; 4]> {
    let (stops, gamma, strength) = (v[0], v[1], v[3] / 100.0 * 0.7);
    let (detail, colour) = (v[4] / 100.0, 1.0 + v[5] / 100.0);
    let gain = 2f32.powf(stops);
    let logs: Vec<f32> = image
        .data
        .par_iter()
        .map(|p| (lum3(straight(*p)) * gain).max(1e-4).ln())
        .collect();
    let (w, h) = (image.width, image.height);
    // Clear pixels have no brightness. They count as the mean of the others,
    // or each would be a hole of the deepest black.
    let average = |of: &[f32]| {
        let each = of.par_iter().zip(&image.data);
        let (sum, n) = each
            .map(|(v, p)| (f64::from(v * p[3]), f64::from(p[3])))
            .reduce(|| (0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        if n > 0.0 { (sum / n) as f32 } else { 0.0 }
    };
    let usual = average(&logs);
    let seen = logs.par_iter().zip(&image.data);
    let logs: Vec<f32> = seen
        .map(|(l, p)| usual + (l - usual) * p[3].min(1.0))
        .collect();
    let base = broad(&logs, (w, h), (v[2] / 2.0).ceil().max(1.0) as usize);
    let mean = average(&base);
    map(image, |x, y| {
        let (p, i) = (image.at(x, y), y as usize * w + x as usize);
        let c = straight(p).map(|c| c * gain);
        let (l, b) = (lum3(c).max(1e-4), base[i]);
        let own = l.ln();
        let squeezed = mean + (b - mean) * (1.0 - strength) + (own - b) * detail;
        let grey = squeezed.exp().powf(1.0 / gamma.max(0.05));
        pack(c.map(|c| grey + (c * grey / l - grey) * colour), p[3])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::IRect;

    /// A sun a thousand times brighter than the even sky around it.
    #[test]
    fn there_is_no_dark_ring_around_a_sun() {
        let side = 120usize;
        let far = |i: usize| {
            let (x, y) = ((i % side) as f32 - 60.0, (i / side) as f32 - 60.0);
            x.hypot(y)
        };
        let light = |i: usize| if far(i) < 10.0 { 100.0 } else { 0.1 };
        let image = Image {
            rect: IRect::new(0, 0, side as i32, side as i32),
            width: side,
            height: side,
            open: true,
            data: (0..side * side)
                .map(|i| [light(i), light(i), light(i), 1.0])
                .collect(),
        };
        let mut v: Values = [0.0; super::super::MAX_PARAMS];
        v[..6].copy_from_slice(&[0.0, 1.0, 30.0, 60.0, 120.0, 0.0]);
        let out = hdr(&image, &v);
        let sky = out[0][0];
        let least = (0..side * side)
            .filter(|&i| far(i) > 12.0)
            .map(|i| out[i][0])
            .fold(f32::MAX, f32::min);
        assert!(least > sky * 0.85, "{least} against {sky}");
    }
}
