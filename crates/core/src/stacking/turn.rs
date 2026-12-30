//! Pictures taken by turning a camera on the spot: how it was turned for
//! each, and its focal length. What the pictures share says both (Szeliski,
//! "Image Alignment and Stitching", 2006).

use super::matching::Pair;
use super::model::{Map3, SAME, inverse, times};

/// Pairs of places that two pictures share, in pixels from their middles.
pub(super) struct Shared {
    pub a: usize,
    pub b: usize,
    /// From `a` to `b`, in the same pixels.
    pub map: Map3,
    pub pairs: Vec<Pair>,
}

pub(super) struct Cameras {
    /// In pixels.
    pub focal: f64,
    /// From each picture's own directions to those of the whole.
    pub turns: Vec<Option<Map3>>,
    /// How the lens bends straight lines: a place at the distance r (half the
    /// longer side is 1) is moved by this times r² of its distance.
    pub bend: f64,
    /// Half the longer side of a picture.
    pub half: f64,
}

pub(super) type V3 = [f64; 3];

pub(super) fn turned(m: &Map3, v: V3) -> V3 {
    m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
}

pub(super) fn flipped(m: &Map3) -> Map3 {
    std::array::from_fn(|i| std::array::from_fn(|j| m[j][i]))
}

pub(super) fn unit(v: V3) -> V3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|c| c / l)
}

/// The turn about an axis by as much as the axis is long.
pub(super) fn about(w: V3) -> Map3 {
    let t = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt();
    if t < 1e-12 {
        return SAME;
    }
    let [x, y, z] = w.map(|v| v / t);
    let ((s, c), k) = (t.sin_cos(), 1.0 - t.cos());
    [
        [c + x * x * k, x * y * k - z * s, x * z * k + y * s],
        [y * x * k + z * s, c + y * y * k, y * z * k - x * s],
        [z * x * k - y * s, z * y * k + x * s, c + z * z * k],
    ]
}

/// The nearest turn to a matrix that is almost one.
fn straightened(m: &Map3) -> Map3 {
    let det = {
        let i = inverse(m);
        i.map_or(1.0, |i| {
            let own = |a: &Map3| {
                a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
                    - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
                    + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
            };
            1.0 / own(&i)
        })
    };
    let by = det.abs().cbrt().copysign(det).recip();
    let mut r = m.map(|row| row.map(|v| v * by));
    for _ in 0..30 {
        let Some(i) = inverse(&r) else {
            break;
        };
        let t = flipped(&i);
        r = std::array::from_fn(|a| std::array::from_fn(|b| (r[a][b] + t[a][b]) / 2.0));
    }
    r
}

/// Focal lengths that a map between two such pictures allows.
fn focals(h: &Map3) -> Option<f64> {
    let h = h.map(|r| r.map(|v| v / h[2][2]));
    let ok = |v: f64| (v.is_finite() && v > 0.0).then(|| v.sqrt());
    let ratio = |a: f64, b: f64| if b.abs() < 1e-14 { f64::NAN } else { a / b };
    let first = ok(ratio(
        -(h[0][0] * h[0][1] + h[1][0] * h[1][1]),
        h[2][0] * h[2][1],
    ));
    let d = h[2][0] * h[2][0] - h[2][1] * h[2][1];
    let top = h[0][1] * h[0][1] + h[1][1] * h[1][1] - h[0][0] * h[0][0] - h[1][0] * h[1][0];
    let second = ok(ratio(top, d));
    // The other camera, from the rows.
    let third = ok(ratio(
        -(h[0][2] * h[1][2]),
        h[0][0] * h[1][0] + h[0][1] * h[1][1],
    ));
    let e = h[0][0] * h[0][0] + h[0][1] * h[0][1] - h[1][0] * h[1][0] - h[1][1] * h[1][1];
    let fourth = ok(ratio(h[1][2] * h[1][2] - h[0][2] * h[0][2], e));
    match (d.abs() > 1e-13, second, first, fourth, third) {
        (true, Some(a), _, Some(b), _) => Some((a * b).sqrt()),
        (true, Some(a), ..) => Some(a),
        (_, _, Some(a), ..) => Some(a),
        (_, _, _, Some(a), _) => Some(a),
        (.., Some(a)) => Some(a),
        _ => None,
    }
}

impl Cameras {
    /// The direction of a place in picture-pixels from its middle, seen by the
    /// picture's own camera.
    pub fn ray(&self, p: (f64, f64)) -> V3 {
        let r2 = (p.0 * p.0 + p.1 * p.1) / (self.half * self.half);
        let k = 1.0 + self.bend * r2;
        unit([p.0 * k, p.1 * k, self.focal])
    }

    /// The other way, for directions ahead of the camera.
    pub fn place(&self, v: V3) -> Option<(f64, f64)> {
        if v[2] < 0.02 {
            return None;
        }
        let q = (v[0] / v[2] * self.focal, v[1] / v[2] * self.focal);
        let mut p = q;
        if self.bend != 0.0 {
            for _ in 0..8 {
                let r2 = (p.0 * p.0 + p.1 * p.1) / (self.half * self.half);
                let k = 1.0 + self.bend * r2;
                p = (q.0 / k, q.1 / k);
            }
        }
        Some(p)
    }

    /// The cameras of `count` pictures. Those that hang together with `first`
    /// get a turn. `bends`: the lens is worked out too.
    pub fn found(
        shared: &[Shared],
        (count, first): (usize, usize),
        half: f64,
        bends: bool,
    ) -> Option<Self> {
        let mut all: Vec<f64> = shared.iter().filter_map(|s| focals(&s.map)).collect();
        all.retain(|f| (half * 0.5..half * 40.0).contains(f));
        all.sort_by(f64::total_cmp);
        let focal = all.get(all.len() / 2).copied().unwrap_or(half * 2.4);
        let mut out = Self {
            focal,
            turns: vec![None; count],
            bend: 0.0,
            half,
        };
        out.turns[first] = Some(SAME);
        let to = [[focal, 0.0, 0.0], [0.0, focal, 0.0], [0.0, 0.0, 1.0]];
        let back = inverse(&to)?;
        // Out from the first one along the surest links.
        while let Some((i, turn)) = shared.iter().find_map(|s| {
            // From the directions of `a` to those of `b`.
            let own = || straightened(&times(&back, &times(&s.map, &to)));
            match (&out.turns[s.a], &out.turns[s.b]) {
                (None, Some(b)) => Some((s.a, times(b, &own()))),
                (Some(a), None) => Some((s.b, times(a, &flipped(&own())))),
                _ => None,
            }
        }) {
            out.turns[i] = Some(turn);
        }
        out.refine(shared, first, bends);
        (half * 0.4..half * 60.0)
            .contains(&out.focal)
            .then_some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stacking::model::apply;

    #[test]
    fn three_turned_pictures_say_how_they_were_turned() {
        let (focal, half) = (900.0, 500.0);
        let to = [[focal, 0.0, 0.0], [0.0, focal, 0.0], [0.0, 0.0, 1.0]];
        let back = inverse(&to).expect("it has one");
        let real = [
            about([0.02, -0.5, 0.0]),
            about([0.0, 0.0, 0.03]),
            about([-0.03, 0.45, 0.01]),
        ];
        let shared: Vec<Shared> = [(0, 1), (1, 2)]
            .iter()
            .map(|&(a, b)| {
                let turn = times(&flipped(&real[b]), &real[a]);
                let map = times(&to, &times(&turn, &back));
                let pairs = (0..60)
                    .map(|i| {
                        (
                            f64::from(i * 53 % 1000) - 500.0,
                            f64::from(i * 97 % 700) - 350.0,
                        )
                    })
                    .map(|p| (p, apply(&map, p)))
                    .filter(|(_, q)| q.0.abs() < 500.0 && q.1.abs() < 350.0)
                    .collect();
                Shared { a, b, map, pairs }
            })
            .collect();
        let mut got = Cameras::found(&shared, (3, 1), half, false).expect("cameras");
        assert!((got.focal - focal).abs() < 2.0, "{}", got.focal);
        got.level();
        let yaw = |t: &Option<Map3>| {
            let v = turned(t.as_ref().expect("a turn"), [0.0, 0.0, 1.0]);
            v[0].atan2(v[2])
        };
        let (a, b) = (yaw(&got.turns[0]), yaw(&got.turns[2]));
        assert!((b - a - 0.95).abs() < 0.01, "{a} {b}");
    }
}
