//! How much darker the corners of a camera's pictures are.

use super::roll::Falloff;
use super::solving::solved;
use super::turn::Shared;
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::transfer::srgb_to_linear;

/// How dark the corners are, from places that lie near the middle of one
/// picture and near the edge of another.
pub(super) fn falloff(
    doc: &Document,
    ids: &[LayerId],
    shared: &[Shared],
    half: f64,
) -> Option<Falloff> {
    let light = |i: usize, p: (f64, f64)| -> Option<f64> {
        let l = doc.layer(ids[i])?;
        let b = l.pixel_bounds();
        let at = |v: f64, from: i32, size: i32| (v + f64::from(size) / 2.0) as i32 + from;
        let rect = IRect::new(at(p.0, b.x, b.w) - 4, at(p.1, b.y, b.h) - 4, 9, 9);
        let px = l.read_canvas(rect.intersect(b));
        let sum: f64 = px
            .iter()
            .map(|p| f64::from(srgb_to_linear(0.3 * p[0] + 0.59 * p[1] + 0.11 * p[2])))
            .sum();
        let mean = sum / px.len().max(1) as f64;
        (0.02..0.9).contains(&mean).then_some(mean)
    };
    // One unknown for how long each picture was exposed, and the two of the
    // corners.
    let n = ids.len() + 2;
    let (mut a, mut b) = (vec![vec![0.0; n]; n], vec![0.0; n]);
    let mut count = 0;
    for s in shared {
        for (p, q) in &s.pairs {
            let (Some(u), Some(v)) = (light(s.a, *p), light(s.b, *q)) else {
                continue;
            };
            let r = |p: &(f64, f64)| (p.0 * p.0 + p.1 * p.1) / (half * half);
            let (ra, rb) = (r(p), r(q));
            let row = [
                (s.a, 1.0),
                (s.b, -1.0),
                (n - 2, ra - rb),
                (n - 1, ra * ra - rb * rb),
            ];
            let want = (u / v).ln();
            for (i, x) in row {
                b[i] += x * want;
                for (j, y) in row {
                    a[i][j] += x * y;
                }
            }
            count += 1;
        }
    }
    if count < 40 {
        return None;
    }
    for (i, row) in a.iter_mut().enumerate() {
        row[i] += if i < ids.len() { 1e-3 } else { 0.5 };
    }
    let found = solved(a, b)?;
    // The logarithm of the falloff, nearly.
    let (x, y) = (found[n - 2], found[n - 1]);
    let end = (x + y).exp() - 1.0;
    let half_way = (x * 0.25 + y * 0.0625).exp() - 1.0;
    let q = (end - 4.0 * half_way) / 0.75;
    let made = Falloff(end - q, q);
    ((-0.7..0.02).contains(&end)).then_some(made)
}
