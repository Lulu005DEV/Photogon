//! The opening of a lens, and the light that glows through it.

/// The outline of an opening with a radius of one: how far it reaches to the
/// left and to the right at each height.
pub struct Opening {
    rows: Vec<(f32, f32)>,
}

/// Heights in the table, from the top to the bottom.
const ROWS: usize = 256;

impl Opening {
    pub fn round() -> Self {
        Self::of(|t| {
            let half = (1.0 - t * t).max(0.0).sqrt();
            Some((-half, half))
        })
    }

    /// `blades` straight sides, bent outwards by `curve` (0 to 1) and turned
    /// by `angle`, in radians.
    pub fn bladed(blades: u32, curve: f32, angle: f32) -> Self {
        if !(3..=16).contains(&blades) {
            return Self::round();
        }
        let part = std::f32::consts::TAU / blades as f32;
        // Many points along the edge; each height has the outermost ones.
        let n = 2048;
        let points: Vec<(f32, f32)> = (0..n)
            .map(|i| {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                let off = (a - angle).rem_euclid(part) - part / 2.0;
                let flat = (part / 2.0).cos() / off.cos();
                let r = flat + (1.0 - flat) * curve.clamp(0.0, 1.0);
                (r * a.cos(), r * a.sin())
            })
            .collect();
        let crossing = |t: f32| {
            let mut span = (f32::MAX, f32::MIN);
            for i in 0..n {
                let (a, b) = (points[i], points[(i + 1) % n]);
                if (a.1 <= t) != (b.1 <= t) {
                    let x = a.0 + (b.0 - a.0) * (t - a.1) / (b.1 - a.1);
                    span = (span.0.min(x), span.1.max(x));
                }
            }
            (span.0 <= span.1).then_some(span)
        };
        Self::of(crossing)
    }

    fn of(span: impl Fn(f32) -> Option<(f32, f32)>) -> Self {
        let at = |i: usize| (i as f32 + 0.5) / ROWS as f32 * 2.0 - 1.0;
        Self {
            rows: (0..ROWS)
                .map(|i| span(at(i)).unwrap_or((0.0, 0.0)))
                .collect(),
        }
    }

    pub(super) fn row(&self, t: f32) -> (f32, f32) {
        let x = ((t + 1.0) / 2.0 * ROWS as f32 - 0.5).clamp(0.0, ROWS as f32 - 1.0);
        let i = (x as usize).min(ROWS - 2);
        let f = x - i as f32;
        let (a, b) = (self.rows[i], self.rows[i + 1]);
        (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
    }
}

/// Which light glows, and how much.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    /// How much more bright places count, from 0 up.
    pub light: f32,
    /// How much stronger their colors get, 0 to 1.
    pub color: f32,
    /// The brightness that glows, from black (0) to white (1).
    pub range: (f32, f32),
}

impl Glow {
    pub const NONE: Self = Self {
        light: 0.0,
        color: 0.0,
        range: (0.75, 1.0),
    };

    /// 0 outside the range, 1 well inside it.
    pub(super) fn share(&self, l: f32) -> f32 {
        let (low, high) = self.range;
        let soft = ((high - low) / 4.0).clamp(0.004, 0.04);
        let up = ((l - low) / soft + 1.0).clamp(0.0, 1.0);
        let down = if high >= 0.999 {
            1.0
        } else {
            ((high - l) / soft + 1.0).clamp(0.0, 1.0)
        };
        up * down
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opening_with_blades_is_smaller_than_a_round_one() {
        let area = |o: &Opening| o.rows.iter().map(|r| r.1 - r.0).sum::<f32>() * 2.0 / ROWS as f32;
        let round = area(&Opening::round());
        assert!((round - std::f32::consts::PI).abs() < 0.02, "{round}");
        let six = area(&Opening::bladed(6, 0.0, 0.3));
        // 3 / 2 * sqrt(3)
        assert!((six - 2.598).abs() < 0.03, "{six}");
        let bent = area(&Opening::bladed(6, 1.0, 0.0));
        assert!((bent - round).abs() < 0.02, "{bent}");
    }
}
