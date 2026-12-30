//! Device links: profiles that turn RGB straight into other RGB. Photoshop
//! keeps a 3D table of a Color Lookup layer as one.
//!
//! Written from the ICC's published specification (ICC.1:2022).

use super::link_curve::{Curve, fixed, numbers, part, word};

/// A grid of colors, the first channel changing slowest.
struct Grid {
    sides: [usize; 3],
    values: Vec<[f32; 3]>,
}

/// What a link does, one after another.
pub struct Link {
    first: Vec<Curve>,
    grid: Option<Grid>,
    middle: Vec<Curve>,
    /// Three rows and what is added to them.
    matrix: Option<[f32; 12]>,
    last: Vec<Curve>,
}

impl Grid {
    fn new(sides: [usize; 3], values: &[f32]) -> Option<Self> {
        let fits = sides.iter().all(|s| (2..=256).contains(s));
        let count: usize = sides.iter().product();
        (fits && values.len() >= count * 3).then(|| Self {
            sides,
            values: values.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
        })
    }

    /// Between the points of the grid it goes by the four corners of the
    /// tetrahedron the color lies in, which keeps grays gray.
    fn at(&self, c: [f32; 3]) -> [f32; 3] {
        let place: [f32; 3] =
            std::array::from_fn(|i| c[i].clamp(0.0, 1.0) * (self.sides[i] - 1) as f32);
        let low: [usize; 3] = std::array::from_fn(|i| (place[i] as usize).min(self.sides[i] - 2));
        let t: [f32; 3] = std::array::from_fn(|i| place[i] - low[i] as f32);
        let mut order = [0, 1, 2];
        order.sort_by(|a, b| t[*b].total_cmp(&t[*a]));
        let point =
            |p: [usize; 3]| self.values[(p[0] * self.sides[1] + p[1]) * self.sides[2] + p[2]];
        let (mut spot, mut before, mut out) = (low, point(low), point(low));
        for i in order {
            spot[i] += 1;
            let next = point(spot);
            for k in 0..3 {
                out[k] += (next[k] - before[k]) * t[i];
            }
            before = next;
        }
        out
    }
}

fn through(curves: &[Curve], c: [f32; 3]) -> [f32; 3] {
    match curves {
        [a, b, d] => [a.at(c[0]), b.at(c[1]), d.at(c[2])],
        _ => c,
    }
}

impl Link {
    /// `None` when it is no link between RGB and RGB, or of a kind that is
    /// not known here.
    pub fn parse(profile: &[u8]) -> Option<Self> {
        if part(profile, 12, 12)? != b"linkRGB RGB " {
            return None;
        }
        let count = word(profile, 128)?.min(100);
        let entry = (0..count).find_map(|i| {
            let at = 132 + 12 * i;
            (part(profile, at, 4)? == b"A2B0").then_some(at)
        })?;
        let table = part(
            profile,
            word(profile, entry + 4)?,
            word(profile, entry + 8)?,
        )?;
        if part(table, 8, 2)? != [3, 3] {
            return None;
        }
        match part(table, 0, 4)? {
            b"mAB " => Self::steps(table),
            b"mft1" => Self::tables(table, 1),
            b"mft2" => Self::tables(table, 2),
            _ => None,
        }
    }

    fn steps(d: &[u8]) -> Option<Self> {
        let [last, matrix, middle, grid, first] = [12, 16, 20, 24, 28].map(|at| word(d, at));
        let grid = match grid? {
            0 => None,
            at => {
                let sides = part(d, at, 3)?;
                let sides = [0, 1, 2].map(|i| usize::from(sides[i]));
                let wide = usize::from(*d.get(at + 16)?);
                let count = sides.iter().product::<usize>() * 3;
                let wide = Some(wide).filter(|w| (1..=2).contains(w))?;
                Some(Grid::new(sides, &numbers(d, at + 20, count, wide)?)?)
            }
        };
        let matrix = match matrix? {
            0 => None,
            at => {
                let all: Option<Vec<f32>> = (0..12).map(|i| fixed(d, at + 4 * i)).collect();
                all?.try_into().ok()
            }
        };
        Some(Self {
            first: Curve::three(d, first?)?,
            grid,
            middle: Curve::three(d, middle?)?,
            matrix,
            last: Curve::three(d, last?)?,
        })
    }

    /// The older kind: tables of numbers all through.
    fn tables(d: &[u8], wide: usize) -> Option<Self> {
        let side = usize::from(*d.get(10)?);
        let size = |at| part(d, at, 2).map(|b| usize::from(u16::from_be_bytes([b[0], b[1]])));
        let (from, to, start) = match wide {
            1 => (256, 256, 48),
            _ => (size(48)?, size(50)?, 52),
        };
        if from < 2 || to < 2 {
            return None;
        }
        let curves = |at: usize, long: usize| {
            let all = numbers(d, at, long * 3, wide)?;
            let each = all.chunks_exact(long);
            Some(each.map(|c| Curve::Table(c.to_vec())).collect())
        };
        let points = side.pow(3) * 3;
        let middle = start + from * 3 * wide;
        Some(Self {
            first: curves(start, from)?,
            grid: Some(Grid::new([side; 3], &numbers(d, middle, points, wide)?)?),
            middle: Vec::new(),
            matrix: None,
            last: curves(middle + points * wide, to)?,
        })
    }

    pub fn color(&self, c: [f32; 3]) -> [f32; 3] {
        let mut c = through(&self.first, c);
        if let Some(grid) = &self.grid {
            c = grid.at(c);
        }
        c = through(&self.middle, c);
        if let Some(m) = &self.matrix {
            c = std::array::from_fn(|r| {
                (0..3).map(|k| m[3 * r + k] * c[k]).sum::<f32>() + m[9 + r]
            });
        }
        through(&self.last, c)
    }
}

#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
