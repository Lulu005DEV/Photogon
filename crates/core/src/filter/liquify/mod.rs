//! Liquify: push, bloat, pucker and twirl the picture with a brush, kept as a
//! grid of displacements so the same strokes can be shown at any size, saved,
//! and applied in full. Parts can be frozen. It has no face detection.

mod hold;
pub(crate) mod packed;
mod read;
mod tools;
mod warp;

use serde::{Deserialize, Serialize};

pub use hold::Hold;
pub use warp::{Preview, apply, load, save, warp_pixels};

/// How the brush changes the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    ForwardWarp,
    Reconstruct,
    /// Evens out the displacements under the brush.
    Smooth,
    TwirlClockwise,
    TwirlCounterclockwise,
    Pucker,
    Bloat,
    /// Moves the picture to the left of the way the brush goes.
    PushLeft,
    /// Protects what it passes over, and lets it go again.
    Freeze,
    Thaw,
}

/// The brush: all sizes are in canvas pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    pub radius: f32,
    /// 0 to 1: how soft the edge is (1 is softest).
    pub density: f32,
    /// 0 to 1: how far a drag carries the picture along.
    pub pressure: f32,
    /// 0 to 1: how fast the brush acts while it stands still.
    pub rate: f32,
    /// The edges of the picture stay where they are.
    pub pin: bool,
}

/// Where each point of the result looks in the original: `look` is added to
/// the position, so a push to the right stores a displacement to the left.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mesh {
    width: i32,
    height: i32,
    step: f32,
    cols: usize,
    rows: usize,
    #[serde(with = "packed")]
    look: Vec<[f32; 2]>,
    /// How much each node is held, 0 to 1. Empty while nothing is.
    #[serde(default, with = "packed")]
    frozen: Vec<f32>,
}

impl Mesh {
    pub fn new(width: i32, height: i32) -> Self {
        // Fine enough for a small brush, and still quick.
        let step = (width.max(height) as f32 / 360.0).max(3.0);
        let cols = (width as f32 / step).ceil() as usize + 2;
        let rows = (height as f32 / step).ceil() as usize + 2;
        Self {
            width,
            height,
            step,
            cols,
            rows,
            look: vec![[0.0; 2]; cols * rows],
            frozen: Vec::new(),
        }
    }

    pub fn is_identity(&self) -> bool {
        self.look
            .iter()
            .all(|d| d[0].abs() < 1e-3 && d[1].abs() < 1e-3)
    }

    pub fn reset(&mut self) {
        self.look.iter_mut().for_each(|d| *d = [0.0; 2]);
    }

    /// The most any point looks away from itself, rounded up.
    pub fn reach(&self) -> i32 {
        let most = self
            .look
            .iter()
            .fold(0.0f32, |m, d| m.max(d[0].abs()).max(d[1].abs()));
        most.ceil() as i32 + 1
    }

    /// Calls `f(node, offset from the centre, weight)` for every node the
    /// brush reaches, and gives back what it says.
    fn dab<T>(
        &self,
        at: (f32, f32),
        brush: Brush,
        mut f: impl FnMut(usize, (f32, f32), f32) -> T,
    ) -> Vec<(usize, T)> {
        let r = brush.radius.max(1.0);
        // Density 1 holds its strength almost to the edge, 0 only in the
        // middle.
        let fall = 0.6 + (1.0 - brush.density.clamp(0.0, 1.0)) * 2.8;
        let nodes = |v: f32, n: usize| {
            let low = ((v - r) / self.step).floor().max(0.0) as usize;
            let high = ((v + r) / self.step).ceil().max(0.0) as usize;
            low..=high.min(n - 1)
        };
        let mut out = Vec::new();
        for j in nodes(at.1, self.rows) {
            for i in nodes(at.0, self.cols) {
                let off = (i as f32 * self.step - at.0, j as f32 * self.step - at.1);
                let t = off.0.hypot(off.1) / r;
                if t < 1.0 {
                    let k = j * self.cols + i;
                    out.push((k, f(k, off, (1.0 - t * t).powf(fall))));
                }
            }
        }
        out
    }

    /// Moves the picture by what `step` says for each node, on top of what
    /// was done before: a node first steps aside and then looks where the
    /// picture there was already looking.
    fn carry(&mut self, at: (f32, f32), brush: Brush, step: impl Fn((f32, f32), f32) -> [f32; 2]) {
        let next = self.dab(at, brush, |k, off, w| {
            let loose = 1.0 - self.frozen.get(k).copied().unwrap_or(0.0);
            let by = step(off, w).map(|v| v * loose);
            let here = (at.0 + off.0, at.1 + off.1);
            let there = self.at(here.0 + by[0], here.1 + by[1]);
            [by[0] + there[0], by[1] + there[1]]
        });
        self.set(next, brush.pin);
    }

    fn set(&mut self, next: Vec<(usize, [f32; 2])>, pin: bool) {
        for (k, v) in next {
            self.look[k] = if pin { self.pinned(k, v) } else { v };
        }
    }

    /// `v` cut short so that node `k` looks inside the picture, and along its
    /// edge if it stands there.
    fn pinned(&self, k: usize, v: [f32; 2]) -> [f32; 2] {
        let at = [k % self.cols, k / self.cols].map(|n| n as f32 * self.step);
        let size = [self.width as f32, self.height as f32];
        std::array::from_fn(|i| {
            if at[i] <= 0.0 || at[i] >= size[i] {
                0.0
            } else {
                (at[i] + v[i]).clamp(0.0, size[i]) - at[i]
            }
        })
    }

    /// 1 inside the picture and 0 beyond its edges.
    fn within(&self, x: f32, y: f32) -> f32 {
        let deep = x
            .min(self.width as f32 - x)
            .min(y)
            .min(self.height as f32 - y);
        (deep + 1.0).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests;
