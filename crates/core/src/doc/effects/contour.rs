//! Contours: a curve that reshapes how an effect fades.

use serde::{Deserialize, Serialize};

use crate::adjust::natural;

/// Points `(input, output)`, both 0.0 to 1.0, sorted by input. The line has
/// a corner at each, or goes round it smoothly.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contour {
    pub points: Vec<(f32, f32)>,
    /// Which points are smooth; none of them when this is empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub smooth: Vec<bool>,
}

impl Default for Contour {
    fn default() -> Self {
        Self::linear()
    }
}

/// The contours the style dialog offers.
pub const PRESETS: [&str; 9] = [
    "Linear",
    "Cone",
    "Cone inverted",
    "Cove",
    "Half round",
    "Gaussian",
    "Ring",
    "Double ring",
    "Sawtooth",
];

impl Contour {
    pub fn linear() -> Self {
        Self::lines(vec![(0.0, 0.0), (1.0, 1.0)])
    }

    /// Points joined by straight lines.
    pub fn lines(points: Vec<(f32, f32)>) -> Self {
        Self {
            points,
            smooth: Vec::new(),
        }
    }

    pub fn is_smooth(&self, i: usize) -> bool {
        self.smooth.get(i).copied().unwrap_or(false)
    }

    /// The same line as short straight pieces, quick to look things up in.
    pub fn ready(&self) -> Self {
        if !self.smooth.contains(&true) {
            return self.clone();
        }
        let last = self.points.len().saturating_sub(1);
        let mut out = Vec::new();
        let mut from = 0;
        for i in 1..=last {
            if self.is_smooth(i) && i < last {
                continue;
            }
            // From one corner to the next runs one curve.
            let run = &self.points[from..=i];
            if run.len() == 2 {
                out.push(run[0]);
            } else {
                let curve = natural(run.to_vec());
                for pair in run.windows(2) {
                    let step = (pair[1].0 - pair[0].0) / 24.0;
                    let xs = (0..24).map(|k| pair[0].0 + step * k as f32);
                    out.extend(xs.map(|x| (x, curve(x).clamp(0.0, 1.0))));
                }
            }
            from = i;
        }
        out.extend(self.points.last());
        Self::lines(out)
    }

    pub fn is_linear(&self) -> bool {
        *self == Self::linear()
    }

    /// One of `PRESETS` by index; anything else is linear.
    pub fn preset(index: usize) -> Self {
        let curve = |f: fn(f32) -> f32| {
            (0..=16)
                .map(|i| i as f32 / 16.0)
                .map(|x| (x, f(x)))
                .collect()
        };
        let points: Vec<(f32, f32)> = match index {
            1 => vec![(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)],
            2 => vec![(0.0, 1.0), (0.5, 0.0), (1.0, 1.0)],
            3 => curve(|x| 1.0 - (1.0 - x) * (1.0 - x)),
            4 => curve(|x| (x * std::f32::consts::FRAC_PI_2).sin()),
            5 => curve(|x| x * x * (3.0 - 2.0 * x)),
            6 => vec![(0.0, 0.0), (0.25, 1.0), (0.5, 0.0), (1.0, 0.0)],
            7 => vec![
                (0.0, 0.0),
                (0.2, 1.0),
                (0.4, 0.0),
                (0.6, 1.0),
                (0.8, 0.0),
                (1.0, 0.0),
            ],
            8 => vec![(0.0, 0.0), (0.5, 1.0), (0.5, 0.0), (1.0, 1.0)],
            _ => return Self::linear(),
        };
        Self::lines(points)
    }

    /// The index in `PRESETS` this contour equals, if any.
    pub fn preset_index(&self) -> Option<usize> {
        (0..PRESETS.len()).find(|&i| Self::preset(i) == *self)
    }

    /// Output for `x`, both clamped to 0..1, along straight lines: see `ready`
    /// for smooth points.
    pub fn eval(&self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        let pts = &self.points;
        let (Some(first), Some(last)) = (pts.first(), pts.last()) else {
            return x;
        };
        if x <= first.0 {
            return first.1.clamp(0.0, 1.0);
        }
        // Later points win at a jump, so a sawtooth drops where it should.
        let Some(at) = pts.iter().rposition(|p| p.0 <= x) else {
            return last.1;
        };
        let Some(b) = pts.get(at + 1) else {
            return pts[at].1.clamp(0.0, 1.0);
        };
        let a = pts[at];
        let span = (b.0 - a.0).max(1e-6);
        (a.1 + (b.1 - a.1) * (x - a.0) / span).clamp(0.0, 1.0)
    }

    /// 256 outputs for fast lookup.
    pub fn table(&self) -> Vec<f32> {
        let ready = self.ready();
        (0..256).map(|i| ready.eval(i as f32 / 255.0)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_and_cone() {
        let l = Contour::linear();
        assert_eq!((l.eval(0.0), l.eval(0.5), l.eval(1.0)), (0.0, 0.5, 1.0));
        let cone = Contour::preset(1);
        assert_eq!(
            (cone.eval(0.25), cone.eval(0.5), cone.eval(0.75)),
            (0.5, 1.0, 0.5)
        );
    }

    #[test]
    fn a_sawtooth_drops_at_its_jump() {
        let saw = Contour::preset(8);
        assert!(saw.eval(0.49) > 0.9);
        assert!(saw.eval(0.51) < 0.1);
        assert!((saw.eval(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_smooth_point_is_gone_round_and_a_corner_is_not() {
        let mut c = Contour::preset(1);
        assert_eq!(c.ready(), c);
        c.set_smooth(1, true);
        let r = c.ready();
        assert!((r.eval(0.5) - 1.0).abs() < 1e-3);
        assert!(r.eval(0.25) > 0.6, "round: {}", r.eval(0.25));
        // Two corners with a smooth point between and one straight piece.
        let mut c = Contour::lines(vec![(0.0, 0.0), (0.5, 1.0), (0.75, 0.2), (1.0, 1.0)]);
        c.set_smooth(2, true);
        assert!((c.ready().eval(0.25) - 0.5).abs() < 1e-5);
        c.set_smooth(2, false);
        assert!(c.smooth.is_empty());
    }

    #[test]
    fn points_come_and_go_and_keep_their_order() {
        let mut c = Contour::linear();
        let i = c.insert(0.4);
        assert_eq!((i, c.points[1]), (1, (0.4, 0.4)));
        c.move_to(1, (2.0, -1.0));
        assert_eq!(c.points[1], (1.0, 0.0));
        c.move_to(0, (0.3, 0.5));
        assert_eq!(c.points[0], (0.0, 0.5), "an end stays at its side");
        assert!(!c.remove(0) && c.remove(1) && !c.remove(1));
    }

    #[test]
    fn every_preset_is_found_by_index_and_stays_in_range() {
        for (i, _) in PRESETS.iter().enumerate() {
            let c = Contour::preset(i);
            assert_eq!(c.preset_index(), Some(i));
            assert!(c.table().iter().all(|v| (0.0..=1.0).contains(v)));
        }
    }
}
