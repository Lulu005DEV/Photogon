//! Stack Images: which picture is sharpest where.

use rayon::prelude::*;

use super::seams::NONE;
use super::small::{Cells, Small, soften};

/// The layer with the most fine detail around each cell.
pub(super) fn sharpest(layers: &[Small], cells: &Cells) -> Vec<u8> {
    let radius = (cells.w.max(cells.h) / 150).max(3);
    let detail: Vec<Vec<f32>> = layers
        .par_iter()
        .map(|l| {
            let mut d = l.detail.clone();
            soften(&mut d, cells.w, cells.h, radius);
            d
        })
        .collect();
    let mut best: Vec<u8> = (0..cells.len())
        .into_par_iter()
        .map(|i| {
            let here = (0..layers.len()).filter(|&n| layers[n].solid[i]);
            here.max_by(|&a, &b| detail[a][i].total_cmp(&detail[b][i]))
                .map_or(NONE, |n| n as u8)
        })
        .collect();
    // Small islands take the choice of what is around them.
    let votes: Vec<Vec<f32>> = (0..layers.len())
        .into_par_iter()
        .map(|n| {
            let mut v: Vec<f32> = best
                .iter()
                .map(|&b| f32::from(u8::from(usize::from(b) == n)))
                .collect();
            soften(&mut v, cells.w, cells.h, radius);
            v
        })
        .collect();
    best.par_iter_mut().enumerate().for_each(|(i, b)| {
        let here = (0..layers.len()).filter(|&n| layers[n].solid[i]);
        if let Some(n) = here.max_by(|&a, &c| votes[a][i].total_cmp(&votes[c][i])) {
            *b = n as u8;
        }
    });
    best
}
