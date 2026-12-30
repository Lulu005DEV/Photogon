//! The curves inside a profile, and reading its numbers.

/// One channel's curve.
pub(super) enum Curve {
    Table(Vec<f32>),
    /// g, a, b, c, d, e, f of the general formula.
    Formula([f32; 7]),
}

pub(super) fn part(d: &[u8], at: usize, len: usize) -> Option<&[u8]> {
    d.get(at..at.checked_add(len)?)
}

pub(super) fn word(d: &[u8], at: usize) -> Option<usize> {
    let b: [u8; 4] = part(d, at, 4)?.try_into().ok()?;
    usize::try_from(u32::from_be_bytes(b)).ok()
}

pub(super) fn fixed(d: &[u8], at: usize) -> Option<f32> {
    let b: [u8; 4] = part(d, at, 4)?.try_into().ok()?;
    Some(i32::from_be_bytes(b) as f32 / 65_536.0)
}

/// `count` numbers of one or two bytes, as 0 to 1.
pub(super) fn numbers(d: &[u8], at: usize, count: usize, wide: usize) -> Option<Vec<f32>> {
    let raw = part(d, at, count.checked_mul(wide)?)?;
    Some(match wide {
        1 => raw.iter().map(|v| f32::from(*v) / 255.0).collect(),
        _ => raw
            .chunks_exact(2)
            .map(|b| f32::from(u16::from_be_bytes([b[0], b[1]])) / 65_535.0)
            .collect(),
    })
}

impl Curve {
    /// Reads one, and says how long it is.
    fn read(d: &[u8], at: usize) -> Option<(Self, usize)> {
        let kind = part(d, at, 4)?;
        if kind == b"para" {
            let form = usize::from(*d.get(at + 9)?);
            let count = *[1, 3, 4, 5, 7].get(form)?;
            let mut p = [1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0f32];
            for (i, v) in p.iter_mut().take(count).enumerate() {
                *v = fixed(d, at + 12 + 4 * i)?;
            }
            let [g, a, b, c, dd, ..] = p;
            // The shorter forms are the long one with parts left out.
            let edge = if a == 0.0 { 0.0 } else { -b / a };
            p = match form {
                0 => [g, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                1 => [g, a, b, 0.0, edge, 0.0, 0.0],
                2 => [g, a, b, 0.0, edge, c, c],
                3 => [g, a, b, c, dd, 0.0, 0.0],
                _ => p,
            };
            return Some((Self::Formula(p), 12 + 4 * count));
        }
        if kind != b"curv" {
            return None;
        }
        let count = word(d, at + 8)?;
        let curve = match count {
            0 => Self::Table(vec![0.0, 1.0]),
            1 => {
                let g = part(d, at + 12, 2)?;
                let g = f32::from(u16::from_be_bytes([g[0], g[1]])) / 256.0;
                Self::Formula([g, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0])
            }
            _ => Self::Table(numbers(d, at + 12, count, 2)?),
        };
        Some((curve, 12 + 2 * count))
    }

    pub(super) fn one(d: &[u8], at: usize) -> Option<Self> {
        Some(Self::read(d, at)?.0)
    }

    /// Three of them one after another; none where `at` is 0.
    pub(super) fn three(d: &[u8], mut at: usize) -> Option<Vec<Self>> {
        let mut out = Vec::new();
        while at > 0 && out.len() < 3 {
            let (curve, long) = Self::read(d, at)?;
            out.push(curve);
            at += long.next_multiple_of(4);
        }
        Some(out)
    }

    pub(super) fn at(&self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        match self {
            Self::Table(t) => {
                let place = x * (t.len() - 1) as f32;
                let low = (place as usize).min(t.len() - 2);
                t[low] + (t[low + 1] - t[low]) * (place - low as f32)
            }
            Self::Formula([g, a, b, c, d, e, f]) => {
                if x >= *d {
                    (a * x + b).max(0.0).powf(*g) + e
                } else {
                    c * x + f
                }
            }
        }
    }
}
