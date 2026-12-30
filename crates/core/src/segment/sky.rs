//! Select Sky: a colour-and-smoothness heuristic. Sky is taken to be smooth,
//! blue or pale grey-white, and joined to the top edge. It will miss sunsets,
//! night skies and skies behind heavy cloud, and may include water or walls
//! of a similar colour that touch the sky.

use super::cutout::{WORK_SIDE, enlarge};
use super::guided::guided_filter;
use super::image::{Image, edge_strength};
use crate::filter::distance::distance_to;

fn sky_colour(p: [f32; 3]) -> bool {
    let (hi, lo) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
    let sat = if hi <= 1e-6 { 0.0 } else { (hi - lo) / hi };
    let blue_ish = p[2] >= p[0] + 0.04 && p[2] >= p[1] && hi > 0.35;
    blue_ish && sat > 0.08 || sat < 0.12 && hi > 0.72
}

/// A soft mask for the sky, or `None` if no sky joined to the top was found.
pub fn find_sky(image: &Image) -> Option<Vec<f32>> {
    let (small, factor) = image.reduced(WORK_SIDE);
    let (w, h) = (small.w, small.h);
    let edges = edge_strength(&small);
    let candidate: Vec<bool> = small
        .px
        .iter()
        .zip(&edges)
        .map(|(&p, &e)| sky_colour(p) && e < 0.35)
        .collect();
    let smooth: Vec<bool> = edges.iter().map(|&e| e < 0.12).collect();
    let mut sky = vec![false; w * h];
    let mut stack: Vec<usize> = (0..w).filter(|&x| candidate[x] && smooth[x]).collect();
    let touching = stack.len();
    stack.iter().for_each(|&i| sky[i] = true);
    while let Some(i) = stack.pop() {
        let (x, y) = (i % w, i / w);
        let near = [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ];
        for j in near.into_iter().flatten() {
            if candidate[j] && !sky[j] {
                sky[j] = true;
                stack.push(j);
            }
        }
    }
    let area = sky.iter().filter(|&&s| s).count();
    if touching * 100 < w * 15 || area * 100 < w * h * 3 {
        return None;
    }
    fill_islands(&mut sky, w, h);
    // Close the gaps that clouds and edges leave inside the sky.
    let reach = 2.0;
    let near = distance_to(&sky, w, h);
    let not_dilated: Vec<bool> = near.iter().map(|&d| d > reach).collect();
    let gap = distance_to(&not_dilated, w, h);
    let closed: Vec<f32> = sky
        .iter()
        .zip(&gap)
        .map(|(&s, &d)| if s || d > reach { 1.0 } else { 0.0 })
        .collect();
    let big = enlarge(&closed, w, h, factor, image.w, image.h);
    Some(guided_filter(image, &big, (factor * 2).clamp(2, 24), 2e-3))
}

/// Clouds, the sun and birds are ringed by the strong edges that the flood
/// refuses to cross, so they sit in the sky as islands. A non-sky patch that
/// does not reach the bottom of the picture (where the ground is) and is not
/// huge is taken to be part of the sky.
fn fill_islands(sky: &mut [bool], w: usize, h: usize) {
    let mut seen = vec![false; w * h];
    for start in 0..w * h {
        if sky[start] || seen[start] {
            continue;
        }
        let (mut stack, mut cells, mut grounded) = (vec![start], Vec::new(), false);
        seen[start] = true;
        while let Some(i) = stack.pop() {
            cells.push(i);
            let (x, y) = (i % w, i / w);
            grounded |= y + 1 == h;
            let near = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                (y > 0).then(|| i - w),
                (y + 1 < h).then(|| i + w),
            ];
            for j in near.into_iter().flatten() {
                if !sky[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        if !grounded && cells.len() * 4 <= w * h {
            cells.iter().for_each(|&i| sky[i] = true);
        }
    }
}
