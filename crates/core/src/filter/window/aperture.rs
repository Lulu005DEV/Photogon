//! A blur the way a lens makes it: every pixel becomes the mean of a patch of
//! its own size, in the shape of the opening. Bright places can count for
//! more, which makes them glow as patches of light.

pub use super::opening::{Glow, Opening};
use rayon::prelude::*;

use crate::filter::Image;
use crate::filter::fx::util::luma;

/// One as a whole number in the running sums. They wrap round, which does no
/// harm as long as no single run is longer than fits.
const ONE: f32 = 65536.0;
/// Four color channels, and the weight.
const N: usize = 5;

/// `image` (premultiplied) with every pixel blurred by `radius`, counted from
/// the corner of the image.
pub fn blur(
    image: &Image,
    opening: &Opening,
    glow: &Glow,
    radius: impl Fn(usize, usize) -> f32 + Sync,
) -> Vec<[f32; 4]> {
    let (w, h) = (image.width, image.data.len() / image.width.max(1));
    let plain = *glow == Glow::NONE;
    let heavy = |p: &[f32; 4]| -> [f32; N] {
        if plain {
            return [p[0], p[1], p[2], p[3], 1.0];
        }
        let l = luma(*p);
        let share = glow.share(l);
        let more = 1.0 + glow.light * 12.0 * share;
        let vivid = 1.0 + glow.color * 2.0 * share;
        let grey = l * p[3];
        let c = [p[0], p[1], p[2]].map(|v| (grey + (v - grey) * vivid).max(0.0) * more);
        [c[0], c[1], c[2], p[3] * more, more]
    };
    // Row by row, the sum of everything before each pixel.
    let mut sums = vec![[0u32; N]; (w + 1) * h];
    sums.par_chunks_mut(w + 1)
        .zip(image.data.par_chunks(w))
        .for_each(|(out, row)| {
            let mut sum = [0u32; N];
            for (x, p) in row.iter().enumerate() {
                for (s, v) in sum.iter_mut().zip(heavy(p)) {
                    *s = s.wrapping_add((v.clamp(0.0, 64.0) * ONE) as u32);
                }
                out[x + 1] = sum;
            }
        });
    let mut out = vec![[0.0f32; 4]; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, line)| {
        let radii: Vec<f32> = (0..w).map(|x| radius(x, y)).collect();
        let most = radii.iter().copied().fold(0.0, f32::max);
        if most < 0.3 {
            line.copy_from_slice(&image.data[y * w..(y + 1) * w]);
            return;
        }
        let mut total = vec![[0.0f32; N]; w];
        let mut area = vec![0.0f32; w];
        let far = most.ceil() as i64;
        for dy in -far..=far {
            // Beyond the edge the last row goes on.
            let sy = (y as i64 + dy).clamp(0, h as i64 - 1) as usize;
            let row = &sums[sy * (w + 1)..(sy + 1) * (w + 1)];
            for x in 0..w {
                let r = radii[x];
                let cover = (r + 0.5 - dy.abs() as f32).clamp(0.0, 1.0);
                if r < 0.3 || cover <= 0.0 {
                    continue;
                }
                let (a, b) = opening.row(dy as f32 / r.max(0.5));
                let (a, b) = (x as f32 + 0.5 + a * r, x as f32 + 0.5 + b * r);
                let (a, b) = (a.min(b - 0.3), b.max(a + 0.3));
                span(row, w, a, b, cover, &mut total[x]);
                area[x] += (b - a) * cover;
            }
        }
        for (x, p) in line.iter_mut().enumerate() {
            let t = &total[x];
            let here = image.data[y * w + x];
            if area[x] <= 0.0 || t[4] <= 0.0 {
                *p = here;
                continue;
            }
            let mean = [t[0], t[1], t[2], t[3]].map(|v| v / t[4]);
            // Under one pixel the blur fades out.
            let much = ((radii[x] - 0.3) / 0.7).clamp(0.0, 1.0);
            *p = std::array::from_fn(|k| here[k] + (mean[k] - here[k]) * much);
        }
    });
    out
}

/// Adds what lies from `a` to `b` in a row.
fn span(row: &[[u32; N]], w: usize, a: f32, b: f32, cover: f32, total: &mut [f32; N]) {
    let edge = w as f32;
    // Beyond the ends the last pixel goes on.
    let (left, right) = ((-a).max(0.0).min(b - a), (b - edge).max(0.0).min(b - a));
    let (a, b) = (a.clamp(0.0, edge), b.clamp(0.0, edge));
    let at = |x: f32| {
        let i = (x as usize).min(w - 1);
        (i, x - i as f32)
    };
    let ((i, fa), (j, fb)) = (at(a), at(b));
    for k in 0..N {
        let one = |i: usize| row[i + 1][k].wrapping_sub(row[i][k]) as f32;
        let whole = row[j][k].wrapping_sub(row[i][k]) as f32;
        let mut sum = whole + one(j) * fb - one(i) * fa;
        if left > 0.0 {
            sum += one(0) * left;
        }
        if right > 0.0 {
            sum += one(w - 1) * right;
        }
        total[k] += sum / ONE * cover;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::IRect;

    fn image(w: i32, h: i32, f: impl Fn(i32, i32) -> [f32; 4]) -> Image {
        Image {
            rect: IRect::new(0, 0, w, h),
            width: w as usize,
            height: h as usize,
            open: false,
            data: (0..w * h).map(|i| f(i % w, i / w)).collect(),
        }
    }

    #[test]
    fn a_point_of_light_becomes_a_disc_of_the_same_light() {
        let dot = image(81, 81, |x, y| {
            if (x, y) == (40, 40) {
                [1.0; 4]
            } else {
                [0.0, 0.0, 0.0, 1.0]
            }
        });
        let out = blur(&dot, &Opening::round(), &Glow::NONE, |_, _| 10.0);
        let sum: f32 = out.iter().map(|p| p[0]).sum();
        assert!((sum - 1.0).abs() < 0.03, "{sum}");
        let at = |x: usize, y: usize| out[y * 81 + x][0];
        let level = 1.0 / (std::f32::consts::PI * 100.0);
        assert!((at(40, 40) - level).abs() < level * 0.05);
        assert!((at(46, 45) - level).abs() < level * 0.05, "flat inside");
        assert!(at(52, 40) == 0.0 && at(48, 48) == 0.0, "nothing outside");
        assert!(out.iter().all(|p| (p[3] - 1.0).abs() < 1e-3));
    }

    #[test]
    fn a_plain_color_stays_and_sharp_places_stay_sharp() {
        let flat = image(60, 40, |_, _| [0.2, 0.5, 0.9, 1.0]);
        let glow = Glow {
            light: 0.5,
            color: 0.0,
            range: (0.1, 1.0),
        };
        for p in blur(&flat, &Opening::round(), &glow, |x, _| x as f32 / 3.0) {
            for (a, b) in p.iter().zip([0.2, 0.5, 0.9, 1.0]) {
                assert!((a - b).abs() < 0.002, "{p:?}");
            }
        }
        let steps = image(60, 40, |x, _| [f32::from(x as u8 % 2); 4]);
        let out = blur(&steps, &Opening::round(), &Glow::NONE, |x, _| {
            if x < 30 { 0.0 } else { 8.0 }
        });
        assert_eq!(out[..30], steps.data[..30]);
        assert!((out[50][0] - 0.5).abs() < 0.1);
    }

    #[test]
    fn light_in_the_range_glows() {
        let dot = image(61, 61, |x, y| {
            let v = if (x - 30).abs() < 2 && (y - 30).abs() < 2 {
                1.0
            } else {
                0.2
            };
            [v, v, v, 1.0]
        });
        let run = |light: f32| {
            let glow = Glow {
                light,
                color: 0.0,
                range: (0.8, 1.0),
            };
            blur(&dot, &Opening::round(), &glow, |_, _| 8.0)[30 * 61 + 30][0]
        };
        assert!(run(1.0) > run(0.0) + 0.1, "{} {}", run(1.0), run(0.0));
    }
}
