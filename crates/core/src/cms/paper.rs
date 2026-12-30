//! The color of the paper. Conversions take the paper for white; absolute
//! colorimetric ones, and proofs that show the paper, put its color back.

use super::Profile;

type Matrix = [[f32; 3]; 3];

/// Linear sRGB to XYZ, both for D50.
pub(super) const SRGB: Matrix = [
    [0.436_074_7, 0.385_064_9, 0.143_080_4],
    [0.222_504_5, 0.716_878_6, 0.060_616_9],
    [0.013_932_2, 0.097_104_5, 0.714_173_3],
];

/// The light ICC profiles are written for.
const D50: [f32; 3] = [0.964_2, 1.0, 0.824_9];

fn times(a: &Matrix, b: &Matrix) -> Matrix {
    let cell = |r: usize, c: usize| (0..3).map(|k| a[r][k] * b[k][c]).sum();
    std::array::from_fn(|r| std::array::from_fn(|c| cell(r, c)))
}

fn inverse(m: &Matrix) -> Matrix {
    let minor = |r: usize, c: usize| {
        let at = |i: usize, j: usize| m[(r + i) % 3][(c + j) % 3];
        at(1, 1) * at(2, 2) - at(1, 2) * at(2, 1)
    };
    let size: f32 = (0..3).map(|c| m[0][c] * minor(0, c)).sum();
    std::array::from_fn(|r| std::array::from_fn(|c| minor(c, r) / size))
}

fn through(m: &Matrix, v: [f32; 3]) -> [f32; 3] {
    m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
}

/// Between colors that take a press's paper for white and colors as they are.
#[derive(Clone, Debug)]
pub struct Paper {
    seen: Matrix,
    back: Matrix,
}

impl Paper {
    /// For linear light of `to_xyz`'s primaries. `None` if the profile does
    /// not say what its paper is like.
    pub fn of(profile: &Profile, to_xyz: &[[f32; 3]; 3]) -> Option<Self> {
        let white = profile.parsed.media_white_point?;
        let white = [white.x as f32, white.y as f32, white.z as f32];
        if white.iter().any(|v| !(0.05..2.0).contains(v)) {
            return None;
        }
        let mut scaled = *to_xyz;
        for (row, (w, d)) in scaled.iter_mut().zip(white.iter().zip(D50)) {
            *row = row.map(|v| v * w / d);
        }
        let seen = times(&inverse(to_xyz), &scaled);
        let back = inverse(&seen);
        Some(Self { seen, back })
    }

    /// The same for linear sRGB.
    pub fn on_screen(profile: &Profile) -> Option<Self> {
        Self::of(profile, &SRGB)
    }

    pub fn seen(&self, light: [f32; 3]) -> [f32; 3] {
        through(&self.seen, light)
    }

    pub fn back(&self, light: [f32; 3]) -> [f32; 3] {
        through(&self.back, light)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn coated_paper_is_a_little_darker_than_the_screen_and_not_neutral() {
        let press = Profile::press_cmyk().unwrap();
        let paper = Paper::on_screen(&press).unwrap();
        let white = paper.seen([1.0; 3]);
        // FOGRA39's paper: about L* 95, a* 0, b* -2.
        let y = 0.222_5 * white[0] + 0.716_9 * white[1] + 0.060_6 * white[2];
        assert!((0.8..0.95).contains(&y), "{white:?}");
        let again = paper.back(white);
        assert!(again.iter().all(|v| (v - 1.0).abs() < 1e-4), "{again:?}");
    }

    #[test]
    fn an_inverse_undoes_its_matrix() {
        let one = times(&SRGB, &inverse(&SRGB));
        for (r, row) in one.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                assert!((v - f32::from(u8::from(r == c))).abs() < 1e-4);
            }
        }
    }
}
