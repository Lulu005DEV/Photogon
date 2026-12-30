//! The sky, found by asking the object model what lies at the top of the
//! picture. The model does not know the word sky, so what it finds is kept
//! only if it reaches the top edge, is smooth, and is not green.

use crate::click::{Click, Hint, Seen};
use crate::{Map, Picture, Result};

/// The work is done on this many places across and down.
const SIDE: usize = 256;
/// Where the model is asked, as parts of the width and height.
const ACROSS: [f32; 5] = [0.06, 0.25, 0.5, 0.75, 0.94];
const DOWN: [f32; 3] = [0.02, 0.09, 0.2];

/// The share of true places.
fn share(of: impl Iterator<Item = bool>) -> f32 {
    let (mut yes, mut all) = (0, 0);
    for v in of {
        yes += usize::from(v);
        all += 1;
    }
    yes as f32 / all.max(1) as f32
}

/// How much the brightness changes from place to place.
fn roughness(p: &Picture) -> Vec<f32> {
    let light: Vec<f32> = p.rgb.iter().map(|c| (c[0] + c[1] + c[2]) / 3.0).collect();
    let at = |x: usize, y: usize| light[y.min(p.h - 1) * p.w + x.min(p.w - 1)];
    let one = |i: usize| {
        let (x, y) = (i % p.w, i / p.w);
        let dx = at(x + 1, y) - at(x.saturating_sub(1), y);
        let dy = at(x, y + 1) - at(x, y.saturating_sub(1));
        dx.hypot(dy) / 2.0
    };
    (0..light.len()).map(one).collect()
}

fn average(p: &Picture, on: &[bool]) -> [f32; 3] {
    let (mut sum, mut n) = ([0.0; 3], 0.0f32);
    for (c, _) in p.rgb.iter().zip(on).filter(|(_, on)| **on) {
        (0..3).for_each(|k| sum[k] += c[k]);
        n += 1.0;
    }
    sum.map(|v| v / n.max(1.0))
}

/// Whether an answer can be sky.
fn fits(on: &[bool], p: &Picture, rough: &[f32]) -> bool {
    let area = share(on.iter().copied());
    if area < 0.003 {
        return false;
    }
    let top = share((0..SIDE).map(|x| (0..3).any(|y| on[y * SIDE + x])));
    let bottom = share(on[SIDE * (SIDE - 3)..].iter().copied());
    let spread = rough.iter().zip(on).filter(|(_, on)| **on);
    let spread = spread.map(|(v, _)| v).sum::<f32>() / (area * on.len() as f32);
    let [r, g, b] = average(p, on);
    let green = g > r + 0.02 && g > b + 0.04;
    // A red wall. Red skies have more yellow in them.
    let red = g < r * 0.5 && b < r * 0.5;
    top > 0.15 && bottom < 0.05 && spread < 0.03 && !green && !red
}

/// Drops patches that neither touch the top nor look like the rest while
/// lying above its lowest place: the sky between two masts stays, a puddle
/// goes.
fn tidy(on: &mut [bool], p: &Picture) {
    let mean = average(p, on);
    let mut seen = vec![false; on.len()];
    let mut patches: Vec<Vec<usize>> = Vec::new();
    for start in 0..on.len() {
        if !on[start] || seen[start] {
            continue;
        }
        let (mut stack, mut patch) = (vec![start], Vec::new());
        seen[start] = true;
        while let Some(i) = stack.pop() {
            patch.push(i);
            let (x, y) = (i % SIDE, i / SIDE);
            let near = [
                (x > 0).then(|| i - 1),
                (x + 1 < SIDE).then(|| i + 1),
                (y > 0).then(|| i - SIDE),
                (y + 1 < SIDE).then(|| i + SIDE),
            ];
            for j in near.into_iter().flatten() {
                if on[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        patches.push(patch);
    }
    let touches = |p: &Vec<usize>| p.iter().any(|i| *i < 3 * SIDE);
    let low = patches.iter().filter(|p| touches(p)).flatten().max();
    let low = low.map_or(0, |i| i / SIDE);
    for patch in patches.iter().filter(|p| !touches(p)) {
        let mut own = vec![false; on.len()];
        patch.iter().for_each(|i| own[*i] = true);
        let color = average(p, &own);
        let far = (0..3)
            .map(|k| (color[k] - mean[k]).abs())
            .fold(0.0, f32::max);
        let above = patch.iter().all(|i| i / SIDE <= low);
        if !above || far > 0.15 || patch.len() < 6 {
            patch.iter().for_each(|i| on[*i] = false);
        }
    }
}

/// A soft map of the sky, or `None` if there is none.
pub fn find(model: &Click, seen: &Seen, picture: &Picture) -> Result<Option<Map>> {
    let small = picture.resized(SIDE, SIDE);
    let rough = roughness(&small);
    let (w, h) = (picture.w as f32, picture.h as f32);
    let mut all = vec![0.0f32; SIDE * SIDE];
    for (x, y) in DOWN.iter().flat_map(|y| ACROSS.iter().map(move |x| (x, y))) {
        for found in model.all(seen, &[Hint::On(x * w, y * h)])? {
            let on: Vec<bool> = found.map.data.iter().map(|v| *v > 0.5).collect();
            if found.sure > 0.7 && fits(&on, &small, &rough) {
                all.iter_mut()
                    .zip(&found.map.data)
                    .for_each(|(a, v)| *a = a.max(*v));
            }
        }
    }
    let mut on: Vec<bool> = all.iter().map(|v| *v > 0.5).collect();
    tidy(&mut on, &small);
    if !on.contains(&true) {
        return Ok(None);
    }
    let data = all
        .iter()
        .zip(&on)
        .map(|(v, on)| if *on { *v } else { v.min(0.3) * 0.5 });
    let map = Map {
        w: SIDE,
        h: SIDE,
        data: data.collect(),
    };
    Ok(Some(map.resized(picture.w, picture.h)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(top: [f32; 3]) -> Picture {
        let half = SIDE * SIDE / 2;
        let color = |i: usize| if i < half { top } else { [0.3, 0.2, 0.1] };
        Picture {
            w: SIDE,
            h: SIDE,
            rgb: (0..SIDE * SIDE).map(color).collect(),
        }
    }

    #[test]
    fn a_blue_top_can_be_sky_and_a_green_one_not() {
        let on: Vec<bool> = (0..SIDE * SIDE).map(|i| i < SIDE * SIDE / 2).collect();
        for (color, sky) in [
            ([0.4, 0.6, 0.9], true),
            ([0.2, 0.6, 0.2], false),
            ([0.7, 0.1, 0.1], false),
        ] {
            let p = picture(color);
            assert_eq!(fits(&on, &p, &roughness(&p)), sky);
        }
        let floor: Vec<bool> = on.iter().map(|v| !v).collect();
        let p = picture([0.4, 0.6, 0.9]);
        assert!(!fits(&floor, &p, &roughness(&p)));
    }

    #[test]
    fn a_puddle_goes_and_a_gap_between_masts_stays() {
        let p = picture([0.4, 0.6, 0.9]);
        let mut on: Vec<bool> = (0..SIDE * SIDE).map(|i| i < SIDE * 100).collect();
        // A ring of mast around a gap, and a puddle on the ground.
        for y in 40..60 {
            for x in 40..60 {
                on[y * SIDE + x] = (44..56).contains(&y) && (44..56).contains(&x);
            }
        }
        (0..20).for_each(|x| on[200 * SIDE + 90 + x] = true);
        tidy(&mut on, &p);
        assert!(on[50 * SIDE + 50] && on[0]);
        assert!(!on[200 * SIDE + 95]);
    }
}
