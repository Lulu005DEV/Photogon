//! Adjustments that look further than one pixel: Clarity and Dehaze, which
//! need the brightness around it, and Grain, which depends on the place.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use super::Adjustment;
use super::light::lum;
use crate::depth::Px;
use crate::filter::fx::{film_grain, lift_haze};
use crate::geom::IRect;

/// Both from -100 to 100.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClarityDehaze {
    pub clarity: i32,
    pub dehaze: i32,
}

/// Amount and roughness from 0 to 100, size in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grain {
    pub amount: i32,
    pub size: f32,
    pub roughness: i32,
    pub seed: u32,
}

impl Default for Grain {
    fn default() -> Self {
        Self {
            amount: 25,
            size: 2.0,
            roughness: 50,
            seed: 1,
        }
    }
}

/// How soft the surroundings are, and how far that reaches.
const SIGMA: f32 = 12.0;
const REACH: i32 = 36;

impl Adjustment {
    /// How many pixels around one have a say in what becomes of it.
    pub fn reach(&self) -> i32 {
        match self {
            Self::ClarityDehaze(c) if *c != ClarityDehaze::default() => REACH,
            _ => 0,
        }
    }

    /// Whether it cannot be done pixel by pixel.
    pub fn looks_around(&self) -> bool {
        matches!(self, Self::ClarityDehaze(_) | Self::Grain(_))
    }

    /// All of an area at once, for the adjustments that cannot be done pixel
    /// by pixel. `None` for the others, which have a mapper.
    pub fn whole(&self, rect: IRect, pixels: &[Px]) -> Option<Vec<Px>> {
        match self {
            Self::ClarityDehaze(c) => Some(c.run(rect, pixels)),
            Self::Grain(g) => Some(g.run(rect, pixels)),
            _ => None,
        }
    }
}

impl ClarityDehaze {
    fn run(&self, rect: IRect, pixels: &[Px]) -> Vec<Px> {
        if *self == Self::default() || rect.is_empty() {
            return pixels.to_vec();
        }
        let near = around(rect.w as usize, pixels);
        let (clarity, haze) = (self.clarity as f32 / 100.0, self.dehaze as f32 / 100.0);
        pixels
            .par_iter()
            .zip(near)
            .map(|(p, near)| {
                let c = [p[0], p[1], p[2]];
                let l = lum(c);
                let mid = 4.0 * l.clamp(0.0, 1.0) * (1.0 - l.clamp(0.0, 1.0));
                let more = clarity * 1.5 * mid * (l - near);
                let c = lift_haze(c.map(|v| v + more), near, haze);
                [c[0], c[1], c[2], p[3]]
            })
            .collect()
    }
}

/// The brightness around each pixel; what is transparent does not count.
fn around(width: usize, pixels: &[Px]) -> Vec<f32> {
    let kernel: Vec<f32> = (-REACH..=REACH)
        .map(|i| (-(i as f32).powi(2) / (2.0 * SIGMA * SIGMA)).exp())
        .collect();
    let height = pixels.len() / width.max(1);
    let flat: Vec<[f32; 2]> = pixels
        .iter()
        .map(|p| [lum([p[0], p[1], p[2]]) * p[3], p[3]])
        .collect();
    let blur = |read: &(dyn Fn(isize, isize) -> Option<[f32; 2]> + Sync)| -> Vec<[f32; 2]> {
        let mut out = vec![[0.0; 2]; pixels.len()];
        out.par_chunks_mut(width).enumerate().for_each(|(y, row)| {
            for (x, o) in row.iter_mut().enumerate() {
                let mut sum = [0.0; 2];
                let mut weight = 0.0;
                for (k, w) in kernel.iter().enumerate() {
                    let step = k as isize - REACH as isize;
                    if let Some(v) = read((y * width + x) as isize, step) {
                        sum = [sum[0] + v[0] * w, sum[1] + v[1] * w];
                        weight += w;
                    }
                }
                *o = sum.map(|s| s / weight);
            }
        });
        out
    };
    let wide = width as isize;
    let across = blur(&|i, step| {
        let x = i % wide + step;
        (x >= 0 && x < wide).then(|| flat[(i + step) as usize])
    });
    let high = height as isize;
    let down = blur(&|i, step| {
        let y = i / wide + step;
        (y >= 0 && y < high).then(|| across[(i + step * wide) as usize])
    });
    down.iter().map(|v| v[0] / v[1].max(1e-6)).collect()
}

impl Grain {
    fn run(&self, rect: IRect, pixels: &[Px]) -> Vec<Px> {
        let width = rect.w.max(1) as usize;
        let (amount, rough) = (self.amount as f32 / 100.0, self.roughness as f32 / 100.0);
        let mut out = pixels.to_vec();
        out.par_chunks_mut(width).enumerate().for_each(|(y, row)| {
            for (x, p) in row.iter_mut().enumerate() {
                let at = (rect.x + x as i32, rect.y + y as i32);
                let noise = film_grain(at, self.size.max(0.5), rough, self.seed);
                let l = lum([p[0], p[1], p[2]]).clamp(0.0, 1.0);
                let mid = 1.0 - (2.0 * l - 1.0).powi(2);
                (0..3).for_each(|i| p[i] += noise * amount * 0.7 * mid);
            }
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gray, with a lighter square in the middle.
    fn scene(rect: IRect) -> Vec<Px> {
        let mut out = Vec::new();
        for y in rect.y..rect.bottom() {
            for x in rect.x..rect.right() {
                let v = if (100..140).contains(&x) && (100..140).contains(&y) {
                    0.6
                } else {
                    0.4
                };
                out.push([v, v, v, 1.0]);
            }
        }
        out
    }

    #[test]
    fn a_part_comes_out_as_it_does_in_the_whole() {
        let all = IRect::new(0, 0, 256, 256);
        let part = IRect::new(80, 90, 64, 32);
        let clear = Adjustment::ClarityDehaze(ClarityDehaze {
            clarity: 60,
            dehaze: 40,
        });
        let grain = Adjustment::Grain(Grain::default());
        for a in [clear, grain] {
            let whole = a.whole(all, &scene(all)).unwrap_or_default();
            let wide = part.inflate(a.reach());
            let some = a.whole(wide, &scene(wide)).unwrap_or_default();
            for y in part.y..part.bottom() {
                for x in part.x..part.right() {
                    let at = |r: IRect| ((y - r.y) * r.w + x - r.x) as usize;
                    let (p, q) = (whole[at(all)], some[at(wide)]);
                    assert!((p[0] - q[0]).abs() < 1e-5, "{x}, {y}: {p:?} {q:?}");
                }
            }
        }
    }

    #[test]
    fn clarity_parts_light_from_dark() {
        let all = IRect::new(0, 0, 240, 240);
        let more = ClarityDehaze {
            clarity: 100,
            dehaze: 0,
        };
        let out = more.run(all, &scene(all));
        let at = |x: usize, y: usize| out[y * 240 + x][0];
        assert!(at(102, 120) > 0.65, "just inside: {}", at(102, 120));
        assert!(at(97, 120) < 0.35, "just outside: {}", at(97, 120));
        assert!((at(20, 20) - 0.4).abs() < 1e-3, "far away");
    }
}
