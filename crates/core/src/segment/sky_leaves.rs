//! The sky that shows between leaves and twigs. Select Sky takes a tree as a
//! whole; the small bright gaps in it are the old sky.

use rayon::prelude::*;

use super::image::Image;
use crate::filter::blur::box_blur;

/// How often the search goes on from the gaps it has found.
const ROUNDS: usize = 4;
/// So far from the sky's color what lies around a gap is at least.
const RIM: f32 = 0.33;
/// Up to this far from the sky's color a pixel is all sky, and from the
/// second number on it is none.
const NEAR: (f32, f32) = (0.07, 0.30);

fn step(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// For each column the lowest row that sky reaches in it or in the columns
/// around. Below that there is water or ground, not a tree before the sky.
fn lowest(mask: &[f32], w: usize, h: usize) -> Vec<usize> {
    let own: Vec<usize> = (0..w)
        .map(|x| (0..h).rev().find(|y| mask[y * w + x] >= 0.5).unwrap_or(0))
        .collect();
    let reach = (w * 15 / 100).max(1);
    (0..w)
        .map(|x| {
            let around = &own[x.saturating_sub(reach)..(x + reach + 1).min(w)];
            around.iter().copied().max().unwrap_or(0)
        })
        .collect()
}

/// The sky's color around each pixel, and how much sky there is around it.
fn sky_near(mask: &[f32], image: &Image, reach: usize) -> (Vec<[f32; 3]>, Vec<f32>) {
    let (w, h) = (image.w, image.h);
    let wide = |mut plane: Vec<f32>| {
        box_blur(&mut plane, w, h, reach);
        box_blur(&mut plane, w, h, reach);
        plane
    };
    let amount = wide(mask.to_vec());
    let [r, g, b] = [0, 1, 2].map(|c| {
        let plane = image.px.par_iter().zip(mask).map(|(p, m)| p[c] * m);
        wide(plane.collect())
    });
    let color = |i: usize| [r[i], g[i], b[i]].map(|v| v / amount[i].max(1e-6));
    ((0..w * h).into_par_iter().map(color).collect(), amount)
}

/// One patch in the color of the sky.
#[derive(Default)]
struct Patch {
    pixels: Vec<usize>,
    /// How far the pixels around it are from the sky's color, in all.
    rim: f32,
    around: f32,
}

/// The patch that `start` belongs to, taken off `like`.
fn patch(like: &mut [f32], far: &[f32], w: usize, start: usize) -> Patch {
    let mut out = Patch::default();
    let mut stack = vec![start];
    like[start] = -like[start];
    while let Some(i) = stack.pop() {
        out.pixels.push(i);
        let x = i % w;
        let near = [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then_some(i + 1),
            i.checked_sub(w),
            Some(i + w).filter(|j| *j < like.len()),
        ];
        for j in near.into_iter().flatten() {
            if like[j] >= 0.5 {
                like[j] = -like[j];
                stack.push(j);
            } else if like[j] >= 0.0 {
                out.rim += far[j];
                out.around += 1.0;
            }
        }
    }
    out
}

/// Adds the gaps to the sky: small patches of its color among something much
/// darker or of another color. A wall like the sky is neither.
pub fn between_leaves(mask: &mut [f32], image: &Image) {
    let (w, h) = (image.w, image.h);
    let side = w.max(h);
    if side == 0 || !mask.iter().any(|m| *m >= 0.5) {
        return;
    }
    let floor = lowest(mask, w, h);
    let reach = (side / 40).max(4);
    let largest = (side / 30).max(6).pow(2);
    for _ in 0..ROUNDS {
        let (color, amount) = sky_near(mask, image, reach);
        let far: Vec<f32> = (0..w * h)
            .into_par_iter()
            .map(|i| {
                let (p, s) = (image.px[i], color[i]);
                (0..3).map(|c| (p[c] - s[c]).powi(2)).sum::<f32>().sqrt()
            })
            .collect();
        let sky: Vec<bool> = mask.iter().map(|m| *m >= 0.5).collect();
        let alike = |i: usize| 1.0 - step(NEAR.0, NEAR.1, far[i]);
        let open = |i: usize| !sky[i] && amount[i] >= 0.004 && i / w < floor[i % w];
        let mut like: Vec<f32> = (0..w * h)
            .into_par_iter()
            .map(|i| if open(i) { alike(i) } else { 0.0 })
            .collect();
        let mut grown = false;
        for i in 0..w * h {
            if like[i] < 0.5 {
                continue;
            }
            let found = patch(&mut like, &far, w, i);
            if found.pixels.len() > largest || found.rim < RIM * found.around {
                continue;
            }
            grown = true;
            // The rim is part leaf and part sky.
            for &i in &found.pixels {
                let near = [
                    Some(i),
                    i.checked_sub(1),
                    Some(i + 1),
                    i.checked_sub(w),
                    Some(i + w),
                ];
                for j in near.into_iter().flatten().filter(|&j| j < w * h) {
                    mask[j] = mask[j].max(alike(j));
                }
            }
        }
        if !grown {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 200;
    const H: usize = 120;

    /// Blue sky down to row 80 and grass below, with a tree in front whose
    /// every fourth place is a gap, a wall in the color of the sky, and a
    /// grayer wall whose panes mirror the sky.
    fn scene() -> (Image, Vec<f32>) {
        let tree = |x: usize, y: usize| (60..120).contains(&x) && (20..110).contains(&y);
        let wall = |x: usize, y: usize| (150..190).contains(&x) && (50..100).contains(&y);
        let gray = |x: usize, y: usize| (10..50).contains(&x) && (10..50).contains(&y);
        let pane = |x: usize, y: usize| gray(x, y) && x % 10 < 5 && y % 10 < 6;
        let gap = |x: usize, y: usize| (x / 2).is_multiple_of(4) && (y / 2).is_multiple_of(3);
        let px = (0..W * H).map(|i| {
            let (x, y) = (i % W, i / W);
            match () {
                () if wall(x, y) => [0.52, 0.71, 0.9],
                () if tree(x, y) && !gap(x, y) => [0.1, 0.2, 0.05],
                () if gray(x, y) && !pane(x, y) => [0.42, 0.55, 0.72],
                () if y < 80 => [0.5, 0.7, 0.92],
                () if (x + y) % 5 == 0 => [0.5, 0.7, 0.9],
                () => [0.2, 0.4, 0.1],
            }
        });
        let image = Image::new(W, H, px.collect());
        let sky = |i: usize| {
            let (x, y) = (i % W, i / W);
            f32::from(u8::from(
                y < 80 && !tree(x, y) && !wall(x, y) && !gray(x, y),
            ))
        };
        (image, (0..W * H).map(sky).collect())
    }

    #[test]
    fn gaps_in_a_tree_are_sky_and_walls_and_glints_are_not() {
        let (image, mut mask) = scene();
        between_leaves(&mut mask, &image);
        let at = |x: usize, y: usize| mask[y * W + x];
        assert!(
            at(64, 24) > 0.9 && at(88, 48) > 0.9,
            "{} {}",
            at(64, 24),
            at(88, 48)
        );
        assert!(at(90, 50) < 0.1, "a leaf {}", at(90, 50));
        assert!(at(170, 70) < 0.2, "the wall {}", at(170, 70));
        assert!(at(22, 23) < 0.2, "a pane {}", at(22, 23));
        assert!(at(20, 105) < 0.1, "a glint in the grass {}", at(20, 105));
    }
}
