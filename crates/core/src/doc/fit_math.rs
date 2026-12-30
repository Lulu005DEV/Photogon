//! The curve arithmetic behind `fit_stroke`.

use kurbo::Vec2;

/// One cubic: start, first handle, second handle, end.
pub(super) type Cubic = [Vec2; 4];

pub(super) fn at(c: &Cubic, t: f64) -> Vec2 {
    let u = 1.0 - t;
    c[0] * (u * u * u) + c[1] * (3.0 * u * u * t) + c[2] * (3.0 * u * t * t) + c[3] * (t * t * t)
}

pub(super) fn first_derivative(c: &Cubic, t: f64) -> Vec2 {
    let u = 1.0 - t;
    ((c[1] - c[0]) * (u * u) + (c[2] - c[1]) * (2.0 * u * t) + (c[3] - c[2]) * (t * t)) * 3.0
}

pub(super) fn second_derivative(c: &Cubic, t: f64) -> Vec2 {
    let u = 1.0 - t;
    ((c[2] - c[1] * 2.0 + c[0]) * u + (c[3] - c[2] * 2.0 + c[1]) * t) * 6.0
}

/// How far along the stroke each point is, from 0 to 1.
pub(super) fn chord_parameters(pts: &[Vec2]) -> Vec<f64> {
    let mut u = vec![0.0];
    for w in pts.windows(2) {
        u.push(u.last().copied().unwrap_or(0.0) + (w[1] - w[0]).hypot());
    }
    let total = u.last().copied().unwrap_or(0.0);
    if total > 0.0 {
        u.iter_mut().for_each(|x| *x /= total);
    }
    u
}

/// The cubic with the given end tangents (`t1` points into the curve at its
/// start, `t2` into the curve at its end) that is closest to `pts`.
pub(super) fn generate(pts: &[Vec2], u: &[f64], t1: Vec2, t2: Vec2) -> Cubic {
    let (p0, p3) = (pts[0], pts[pts.len() - 1]);
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (&p, &t) in pts.iter().zip(u) {
        let w = 1.0 - t;
        let (b0, b1, b2, b3) = (w * w * w, 3.0 * w * w * t, 3.0 * w * t * t, t * t * t);
        let (a1, a2) = (t1 * b1, t2 * b2);
        c00 += a1.dot(a1);
        c01 += a1.dot(a2);
        c11 += a2.dot(a2);
        let rest = p - (p0 * (b0 + b1) + p3 * (b2 + b3));
        x0 += a1.dot(rest);
        x1 += a2.dot(rest);
    }
    let det = c00 * c11 - c01 * c01;
    let (mut left, mut right) = if det.abs() < 1e-12 {
        (0.0, 0.0)
    } else {
        ((x0 * c11 - x1 * c01) / det, (c00 * x1 - c01 * x0) / det)
    };
    let span = (p3 - p0).hypot();
    if left < 1e-6 * span || right < 1e-6 * span {
        left = span / 3.0;
        right = span / 3.0;
    }
    [p0, p0 + t1 * left, p3 + t2 * right, p3]
}

/// One Newton-Raphson step moving each parameter towards its point.
pub(super) fn reparameterise(c: &Cubic, pts: &[Vec2], u: &[f64]) -> Vec<f64> {
    pts.iter()
        .zip(u)
        .map(|(&p, &t)| {
            let d = at(c, t) - p;
            let (q1, q2) = (first_derivative(c, t), second_derivative(c, t));
            let den = q1.dot(q1) + d.dot(q2);
            if den.abs() < 1e-12 {
                t
            } else {
                (t - d.dot(q1) / den).clamp(0.0, 1.0)
            }
        })
        .collect()
}

/// The largest squared distance from a point to the curve, and where.
pub(super) fn worst(c: &Cubic, pts: &[Vec2], u: &[f64]) -> (f64, usize) {
    let mut out = (0.0, pts.len() / 2);
    for (i, (&p, &t)) in pts.iter().zip(u).enumerate().skip(1) {
        let d = (at(c, t) - p).hypot2();
        if d >= out.0 {
            out = (d, i);
        }
    }
    out
}
