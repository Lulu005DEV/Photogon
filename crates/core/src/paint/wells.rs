//! The two paint wells of the Mixer Brush: a reservoir with the paint it was
//! loaded with, and a pickup well for what it takes off the canvas.

use super::mixer::{premultiplied, straight};
use super::rng::Rng;
use crate::color::{Rgba8, from_f32, to_f32};
use crate::composite::render_look;
use crate::depth::Px;
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::tile::InkPx;

/// Paint for each place under the brush, premultiplied.
#[derive(Clone, Debug, PartialEq)]
pub struct Wells {
    pub(super) side: i32,
    pub(super) reservoir: Vec<Px>,
    pub(super) pickup: Vec<Px>,
    /// When each place runs dry, 0 (last) to 1 (first): a dry brush streaks.
    pub(super) dries: Vec<f32>,
    /// How much of the reservoir is used up, 0 to 1.
    pub(super) used: f32,
}

/// As many places as a brush of this size needs.
pub(super) fn side_of(size: f32) -> i32 {
    // Its corners reach further when it is turned.
    (size * 1.5).ceil().max(1.0) as i32 + 3
}

fn hairs(side: i32) -> Vec<f32> {
    let mut rng = Rng::new(4711);
    let cell = (side as f32 / 40.0).clamp(1.0, 6.0);
    let across = (side as f32 / cell).ceil() as usize + 1;
    let grid: Vec<f32> = (0..across * across).map(|_| rng.unit()).collect();
    let at = |i: i32| {
        let (x, y) = (i % side, i / side);
        let (gx, gy) = ((x as f32 / cell) as usize, (y as f32 / cell) as usize);
        grid[gy * across + gx]
    };
    (0..side * side).map(at).collect()
}

impl Wells {
    /// A clean brush of `size`, loaded with one color.
    pub fn solid(color: Rgba8, size: f32) -> Self {
        let side = side_of(size);
        let paint = premultiplied(to_f32(color));
        Self {
            side,
            reservoir: vec![paint; (side * side) as usize],
            pickup: vec![[0.0; 4]; (side * side) as usize],
            dries: hairs(side),
            used: 0.0,
        }
    }

    /// Loads what lies under a brush of `size` at `at`: from `layer`, or from
    /// the whole picture. Empty places stay without paint.
    pub fn sample(doc: &Document, layer: Option<LayerId>, at: (f32, f32), size: f32) -> Self {
        let mut wells = Self::solid([0; 4], size);
        let side = wells.side;
        let rect = square(at, side);
        let seen = match layer.and_then(|id| doc.layer(id)) {
            Some(l) => doc.layer_shown(l, rect),
            None => render_look(doc, rect),
        };
        let canvas = doc.canvas();
        for (i, p) in seen.iter().enumerate() {
            let at = (rect.x + i as i32 % side, rect.y + i as i32 / side);
            if canvas.contains(at.0, at.1) {
                wells.reservoir[i] = premultiplied(*p);
            }
        }
        wells
    }

    /// The same paint in other values: `f` gets straight colors.
    pub(super) fn turned(&self, f: impl Fn(Vec<Px>) -> Vec<Px>) -> Self {
        let turn = |well: &[Px]| -> Vec<Px> {
            let px = f(well.iter().map(|p| straight(*p)).collect());
            px.into_iter().map(premultiplied).collect()
        };
        Self {
            reservoir: turn(&self.reservoir),
            pickup: turn(&self.pickup),
            dries: self.dries.clone(),
            ..*self
        }
    }

    /// How paint looks whose black is in other wells.
    pub(super) fn printed(&self, black: &Self, f: impl Fn(&[InkPx]) -> Vec<Px>) -> Self {
        let turn = |colors: &[Px], black: &[Px]| -> Vec<Px> {
            let both = colors.iter().zip(black).map(|(c, k)| {
                let (c, k) = (straight(*c), straight(*k));
                [c[0], c[1], c[2], c[3], k[0]]
            });
            let px = f(&both.collect::<Vec<_>>());
            px.into_iter().map(premultiplied).collect()
        };
        Self {
            reservoir: turn(&self.reservoir, &black.reservoir),
            pickup: turn(&self.pickup, &black.pickup),
            dries: self.dries.clone(),
            ..*self
        }
    }

    /// The same paint mixed to one color.
    pub fn mixed(mut self) -> Self {
        let paint = self.mean();
        self.reservoir.fill(paint);
        self
    }

    fn mean(&self) -> Px {
        let half = self.side as f32 / 2.0;
        let mut sum = [0.0_f32; 4];
        for (i, p) in self.reservoir.iter().enumerate() {
            let (x, y) = (i as i32 % self.side, i as i32 / self.side);
            let r = (x as f32 + 0.5 - half).hypot(y as f32 + 0.5 - half);
            if r * 3.0 <= half * 2.0 {
                (0..4).for_each(|k| sum[k] += p[k]);
            }
        }
        if sum[3] <= 0.0 {
            return [0.0; 4];
        }
        [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3], 1.0]
    }

    /// The paint in the reservoir as one color, for a swatch.
    pub fn color(&self) -> Rgba8 {
        from_f32(self.mean())
    }

    /// What the reservoir and the pickup well hold, as a picture `side` wide.
    pub fn look(&self) -> (u32, Vec<Rgba8>) {
        let left = 1.0 - self.used;
        let px = self.reservoir.iter().zip(&self.pickup).map(|(r, p)| {
            let all = [0, 1, 2, 3].map(|k| r[k] * left * (1.0 - p[3] * 0.5) + p[k] * 0.5);
            from_f32(straight(all))
        });
        (self.side as u32, px.collect())
    }

    /// Washes out what was taken off the canvas.
    pub fn clean(&mut self) {
        self.pickup.fill([0.0; 4]);
    }

    /// Fills the reservoir up again with the paint it had.
    pub fn load(&mut self) {
        self.used = 0.0;
    }

    /// For a brush of another size: the paint is spread over it.
    pub(super) fn sized(self, size: f32) -> Self {
        let side = side_of(size);
        if side == self.side {
            return self;
        }
        let from = self.side;
        let spread = |old: &[Px]| -> Vec<Px> {
            let at = |v: i32| (v * from / side).min(from - 1);
            (0..side * side)
                .map(|i| old[(at(i / side) * from + at(i % side)) as usize])
                .collect()
        };
        Self {
            side,
            reservoir: spread(&self.reservoir),
            pickup: spread(&self.pickup),
            dries: hairs(side),
            used: self.used,
        }
    }
}

/// The square of the canvas that wells `side` wide lie over at `at`.
pub(super) fn square(at: (f32, f32), side: i32) -> IRect {
    let half = side / 2;
    IRect::new(
        at.0.floor() as i32 - half,
        at.1.floor() as i32 - half,
        side,
        side,
    )
}
