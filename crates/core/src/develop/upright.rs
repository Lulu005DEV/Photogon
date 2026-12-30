//! The turn of a picture in space, and the one that sets guides upright.

use super::masks::Place;
use super::space::{Mat3, mul};

/// How far away the picture is seen from, in halves of its longer side.
const FAR: f32 = 2.2;

pub(super) fn rotation(pitch: f32, yaw: f32, roll: f32) -> Mat3 {
    let ((sp, cp), (sy, cy), (sr, cr)) = (pitch.sin_cos(), yaw.sin_cos(), roll.sin_cos());
    let x = [[1.0, 0.0, 0.0], [0.0, cp, -sp], [0.0, sp, cp]];
    let y = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let z = [[cr, -sr, 0.0], [sr, cr, 0.0], [0.0, 0.0, 1.0]];
    mul(&z, &mul(&y, &x))
}

pub(super) fn seen(m: &Mat3, p: [f32; 2]) -> [f32; 2] {
    let v = [p[0], p[1], FAR];
    let [x, y, z] = m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2]);
    let z = if z.abs() < 1e-3 { 1e-3 } else { z };
    [x / z * FAR, y / z * FAR]
}

/// The turn that makes the guides stand upright or lie level.
pub(super) fn upright(guides: &[[Place; 2]], size: (f32, f32)) -> [f32; 3] {
    let half = size.0.max(size.1) / 2.0;
    let own = |p: Place| [(p[0] - 0.5) * size.0 / half, (p[1] - 0.5) * size.1 / half];
    let lines: Vec<_> = guides.iter().map(|g| [own(g[0]), own(g[1])]).collect();
    let cost = |v: [f32; 3]| {
        let m = rotation(v[0], v[1], v[2]);
        let off: f32 = lines
            .iter()
            .map(|[a, b]| {
                let stands = (b[1] - a[1]).abs() > (b[0] - a[0]).abs();
                let (p, q) = (seen(&m, *a), seen(&m, *b));
                let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
                let long = dx.hypot(dy).max(1e-6);
                (if stands { dx } else { dy } / long).powi(2)
            })
            .sum();
        // Of several ways to do it, the one that turns least. One line alone
        // turns the picture and does not tilt it.
        let still = if lines.len() < 2 { 1.0 } else { 1e-4 };
        off + still * (v[0] * v[0] + v[1] * v[1]) + 1e-6 * v[2] * v[2]
    };
    let mut best = [0.0f32; 3];
    let mut low = cost(best);
    let mut step = 0.1;
    while step > 1e-5 {
        let mut moved = false;
        for i in 0..3 {
            for way in [step, -step] {
                let mut next = best;
                next[i] = (next[i] + way).clamp(-0.7, 0.7);
                let c = cost(next);
                if c < low {
                    (best, low, moved) = (next, c, true);
                }
            }
        }
        if !moved {
            step *= 0.6;
        }
    }
    best
}
