//! Inpainting: fill a hole with texture copied from the pixels around it.
//!
//! This is the classical method (patch search with PatchMatch, voting and a
//! coarse-to-fine pass), not a learned one. It continues textures and edges
//! well enough for small blemishes; it cannot invent what it has not seen,
//! and it knows nothing about shadows or reflections. With a `Filler`, which
//! is a trained model when the person has downloaded one, the shapes come
//! from there (`by_model`).

mod busy;
mod by_model;
#[cfg(test)]
mod by_model_tests;
mod copies;
mod even;
mod grid;
mod join;
mod layer;
mod matcher;
mod meld;
mod peel;
mod refill;
mod scale;
mod tones;
mod vote;

pub use by_model::Filler;
pub use layer::{Inpaint, inpaint, inpaint_onto};
pub use refill::{FillTo, Refill, Refilled, Rotation, refill, sampling_area};
pub use tones::Adapt;

use super::rng::Rng;
use crate::filter::distance::distance_to;
use grid::Grid;
use matcher::{Field, Matcher};

/// How far to look for a better match once there is a fair one, in pixels.
const NEARBY: f32 = 24.0;

/// On the smallest copy the hole is so many patches thick. Smaller ones would
/// lose what is narrower than a patch there and could go on in the hole.
const LEAST: usize = 3;

/// Runs the passes of one level and returns the matches it ended with. Only
/// the first, smallest level looks everywhere; after that the matches are
/// about right and need no more than some looking around.
fn refine(
    g: &mut Grid,
    r: usize,
    passes: usize,
    from: Option<(&Field, usize)>,
    rng: &mut Rng,
) -> Option<Field> {
    let known: Vec<bool> = g.hole.iter().map(|h| !h).collect();
    let depth = distance_to(&known, g.w, g.h);
    let mut peeled = match from {
        Some(_) => None,
        None => Some(peel::peel(g, r, &depth)?),
    };
    let mut field: Option<Field> = None;
    let far = if from.is_some() { NEARBY } else { f32::MAX };
    for pass in 0..passes {
        let m = Matcher::new(g, r, &depth);
        if field.is_none() {
            field = match (from, peeled.take()) {
                (Some((coarse, w)), _) => m.lift(coarse, w, rng),
                (None, first) => m.completed(first?, rng),
            };
        }
        let current = field.as_mut()?;
        m.sweep(current, rng, pass % 2 == 0, far);
        let updates = m.vote(current);
        drop(m);
        for (i, px, busy) in updates {
            g.px[i] = px;
            g.busy[i] = busy;
        }
    }
    field
}

/// Fills the hole of `fine`. The flag says whether any patch could be
/// matched; if not, the hole holds only a smooth blend of its surroundings.
fn fill(fine: Grid, radius: usize, passes: usize, seed: u32) -> (Grid, bool) {
    fill_with(fine, radius, passes, seed, true)
}

/// As `fill`; without `meet` the pieces keep the colors they came with.
fn fill_with(mut fine: Grid, radius: usize, passes: usize, seed: u32, meet: bool) -> (Grid, bool) {
    let patch = 2 * radius + 1;
    fine.busy = busy::of(&fine);
    let mut levels = vec![fine];
    while levels.len() < 8 {
        let Some(top) = levels.last() else { break };
        if top.hole_depth() * 2.0 <= (LEAST * patch) as f32 || top.w.min(top.h) < 4 * patch {
            break;
        }
        let smaller = top.half();
        levels.push(smaller);
    }
    let mut rng = Rng::new(seed);
    let mut carried: Option<(Field, usize)> = None;
    let mut matched = false;
    for l in (0..levels.len()).rev() {
        let (finer, coarser) = levels.split_at_mut(l + 1);
        let g = &mut finer[l];
        match coarser.first() {
            Some(c) => g.take_from(c),
            None => g.diffuse(),
        }
        let from = carried.as_ref().map(|(f, w)| (f, *w));
        let more = match (from.is_some(), l) {
            (false, _) => passes * 6,
            (true, 0) => passes.div_ceil(2),
            (true, _) => passes,
        };
        let field = refine(g, radius, more, from, &mut rng);
        matched = field.is_some();
        carried = field.map(|f| (f, g.w));
    }
    let mut done = levels.swap_remove(0);
    if let Some((field, _)) = &mut carried {
        let known: Vec<bool> = done.hole.iter().map(|h| !h).collect();
        let depth = distance_to(&known, done.w, done.h);
        let m = Matcher::new(&done, radius, &depth);
        (0..4).for_each(|i| m.join(field, i % 2 == 0));
        drop(m);
        meld::meld(&mut done, field, meet);
    }
    (done, matched)
}
