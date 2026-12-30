//! Panorama: which picture is used where. The seams run where neighboring
//! pictures look most alike, so they go around things rather than through
//! them.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

use super::small::{Cells, Small, soften};

/// No picture here.
pub(super) const NONE: u8 = u8::MAX;

/// A color offset for each layer that brings the overlaps closest together,
/// so that a darker picture does not count as a different one.
fn offsets(layers: &[Small]) -> Vec<[f32; 3]> {
    let n = layers.len();
    let mut apart = vec![vec![([0.0f32; 3], 0.0f32); n]; n];
    for a in 0..n {
        for b in 0..n {
            let (one, two) = (&layers[a], &layers[b]);
            let (mut sum, mut count) = ([0.0f64; 3], 0.0f64);
            for i in (0..one.color.len()).filter(|&i| a != b && one.solid[i] && two.solid[i]) {
                for (c, s) in sum.iter_mut().enumerate() {
                    *s += f64::from(two.color[i][c] - one.color[i][c]);
                }
                count += 1.0;
            }
            if count > 0.0 {
                apart[a][b] = (sum.map(|s| (s / count) as f32), count as f32);
            }
        }
    }
    let mut out = vec![[0.0f32; 3]; n];
    for _ in 0..60 {
        for a in 0..n {
            let (mut sum, mut weight) = ([0.0; 3], 0.0);
            for b in 0..n {
                let (d, w) = apart[a][b];
                for c in 0..3 {
                    sum[c] += w * (d[c] + out[b][c]);
                }
                weight += w;
            }
            if weight > 0.0 {
                out[a] = sum.map(|s| s / weight);
            }
        }
        // Only the differences matter; keep the middle at 0.
        for c in 0..3 {
            let mean = out.iter().map(|o| o[c]).sum::<f32>() / n as f32;
            out.iter_mut().for_each(|o| o[c] -= mean);
        }
    }
    out
}

/// How much the pictures at a cell differ, in 48 steps; blurred, so that a
/// seam keeps some distance from what differs.
fn differences(layers: &[Small], cells: &Cells) -> Vec<u8> {
    let shift = offsets(layers);
    let mut out: Vec<f32> = (0..cells.len())
        .map(|i| {
            let mut range = [(f32::MAX, f32::MIN); 3];
            for (layer, s) in layers.iter().zip(&shift).filter(|(l, _)| l.solid[i]) {
                for c in 0..3 {
                    let v = layer.color[i][c] + s[c];
                    range[c] = (range[c].0.min(v), range[c].1.max(v));
                }
            }
            range.iter().map(|r| (r.1 - r.0).max(0.0)).sum()
        })
        .collect();
    soften(&mut out, cells.w, cells.h, 2);
    out.iter()
        .map(|v| ((v * 1.5).sqrt() * 47.0).clamp(0.0, 47.0) as u8)
        .collect()
}

/// Steps from each cell of a picture to its nearest edge.
fn depth(solid: &[bool], w: usize, h: usize) -> Vec<u32> {
    let mut out = vec![u32::MAX; solid.len()];
    let mut queue = VecDeque::new();
    for (i, s) in solid.iter().enumerate() {
        let edge = i % w == 0 || i % w == w - 1 || i < w || i >= w * (h - 1);
        if !s || edge {
            out[i] = 0;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        for j in around(i, w, h) {
            if out[j] == u32::MAX {
                out[j] = out[i] + 1;
                queue.push_back(j);
            }
        }
    }
    out
}

pub(super) fn around(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    [
        (x > 0).then(|| i - 1),
        (x + 1 < w).then(|| i + 1),
        (y > 0).then(|| i - w),
        (y + 1 < h).then(|| i + w),
    ]
    .into_iter()
    .flatten()
}

/// The layer to use for each cell.
pub(super) fn panorama(layers: &[Small], cells: &Cells) -> Vec<u8> {
    let (w, h) = (cells.w, cells.h);
    let deep: Vec<Vec<u32>> = layers.iter().map(|l| depth(&l.solid, w, h)).collect();
    let mut out = vec![NONE; cells.len()];
    let mut has = vec![false; layers.len()];
    for (i, v) in out.iter_mut().enumerate() {
        let mut here = (0..layers.len()).filter(|&n| layers[n].solid[i]);
        if let (Some(n), None) = (here.next(), here.next()) {
            *v = n as u8;
            has[n] = true;
        }
    }
    // A picture that is covered everywhere starts from its middle.
    for n in (0..layers.len()).filter(|&n| !has[n]) {
        let most = deep[n].iter().copied().max().unwrap_or(0);
        for i in 0..cells.len() {
            let best = (0..layers.len()).all(|m| m == n || deep[n][i] > deep[m][i]);
            if most > 0 && out[i] == NONE && deep[n][i] * 10 >= most * 8 && best {
                out[i] = n as u8;
            }
        }
    }
    flood(&mut out, layers, &differences(layers, cells), w, h);
    out
}

/// Lets the pieces grow into the overlaps, first through what differs, so
/// that they meet where the pictures are alike.
fn flood(out: &mut [u8], layers: &[Small], differs: &[u8], w: usize, h: usize) {
    let mut heap = BinaryHeap::new();
    let mut order = 0u32;
    let mut push = |heap: &mut BinaryHeap<_>, level: u8, i: usize, n: u8| {
        order += 1;
        heap.push((level, Reverse(order), i, n));
    };
    for i in 0..out.len() {
        if out[i] != NONE {
            for j in around(i, w, h).filter(|&j| out[j] == NONE) {
                if layers[usize::from(out[i])].solid[j] {
                    push(&mut heap, differs[j], j, out[i]);
                }
            }
        }
    }
    while let Some((level, _, i, n)) = heap.pop() {
        if out[i] != NONE {
            continue;
        }
        out[i] = n;
        for j in around(i, w, h).filter(|&j| out[j] == NONE) {
            if layers[usize::from(n)].solid[j] {
                push(&mut heap, differs[j].min(level), j, n);
            }
        }
    }
    // Places the growth could not reach: the first picture that has them.
    for (i, v) in out.iter_mut().enumerate().filter(|(_, v)| **v == NONE) {
        if let Some(n) = layers.iter().position(|l| l.solid[i]) {
            *v = n as u8;
        }
    }
}
