//! Color Adaptation: how far pieces may differ in tone from where they go.
//! The picture is split into what changes slowly and the rest; pieces are
//! looked for in the rest, and the slow part runs on smoothly over the hole.

use serde::{Deserialize, Serialize};

use super::grid::{Grid, P};
use crate::filter::blur::box_blur;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Adapt {
    /// Pieces keep their own colors.
    None,
    /// Their edges are made to meet.
    #[default]
    Default,
    /// For slopes of light, like a sky.
    High,
    VeryHigh,
}

impl Adapt {
    /// How much of the slow part is taken out before the search.
    fn part(self) -> f32 {
        match self {
            Self::None | Self::Default => 0.0,
            Self::High => 0.6,
            Self::VeryHigh => 1.0,
        }
    }
}

/// The slow part of the picture with the hole filled smoothly: `radius` is
/// how wide a slope has to be to count as one.
fn slow(g: &Grid, radius: usize) -> Vec<P> {
    let mut smooth = Grid {
        w: g.w,
        h: g.h,
        px: g.px.clone(),
        busy: Vec::new(),
        hole: g.hole.clone(),
        barred: Vec::new(),
    };
    smooth.diffuse();
    let planes: [Vec<f32>; 4] = std::array::from_fn(|k| {
        let mut one: Vec<f32> = smooth.px.iter().map(|p| p[k]).collect();
        // Three times is nearly a Gaussian blur.
        (0..3).for_each(|_| box_blur(&mut one, g.w, g.h, radius));
        one
    });
    (0..g.w * g.h)
        .map(|i| std::array::from_fn(|k| planes[k][i]))
        .collect()
}

/// Takes the slow part out of `g` and gives it back, for `restore`.
pub(super) fn take_out(g: &mut Grid, adapt: Adapt, radius: usize) -> Option<Vec<P>> {
    let part = adapt.part();
    if part <= 0.0 {
        return None;
    }
    let mut slow = slow(g, radius);
    for (p, s) in g.px.iter_mut().zip(&mut slow) {
        *s = s.map(|v| v * part);
        s[3] = 0.0;
        (0..3).for_each(|k| p[k] = p[k] - s[k] + 0.5 * part);
    }
    Some(slow)
}

pub(super) fn restore(px: &mut [P], slow: &[P], adapt: Adapt) {
    let half = 0.5 * adapt.part();
    for (p, s) in px.iter_mut().zip(slow) {
        (0..3).for_each(|k| p[k] = (p[k] + s[k] - half).clamp(0.0, 1.0));
    }
}
