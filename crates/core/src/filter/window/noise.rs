//! The grain that a blur takes away, given back.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::filter::Image;
use crate::filter::fx::film_grain;
use crate::filter::fx::util::{luma, random};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grain {
    Uniform,
    Gaussian,
    #[default]
    Film,
}

impl Grain {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Gaussian, "Gaussian"),
        (Self::Uniform, "Uniform"),
        (Self::Film, "Grain"),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Noise {
    pub on: bool,
    pub kind: Grain,
    /// All but the size from 0 to 1.
    pub amount: f32,
    /// In pixels.
    pub size: f32,
    pub rough: f32,
    pub color: f32,
    pub highlights: f32,
}

impl Default for Noise {
    fn default() -> Self {
        Self {
            on: false,
            kind: Grain::Film,
            amount: 0.2,
            size: 1.5,
            rough: 0.5,
            color: 0.0,
            highlights: 0.5,
        }
    }
}

fn speck(kind: Grain, (x, y): (i32, i32), n: &Noise, seed: u32) -> f32 {
    let r = |k: u32| random(x, y, seed.wrapping_mul(97).wrapping_add(k));
    match kind {
        Grain::Uniform => r(1) - 0.5,
        // Box and Muller; as wide as the even kind.
        Grain::Gaussian => {
            let far = (-2.0 * r(1).max(1e-6).ln()).sqrt();
            far * (std::f32::consts::TAU * r(2)).cos() * 0.289
        }
        Grain::Film => film_grain((x, y), n.size.max(0.5), n.rough, seed),
    }
}

/// Adds it where a pixel lost its own: `lost` is from 0 to 1.
pub(super) fn add(image: &mut Image, n: &Noise, lost: &[f32]) {
    let (w, rect) = (image.width, image.rect);
    image
        .data
        .par_iter_mut()
        .zip(lost)
        .enumerate()
        .for_each(|(i, (p, lost))| {
            if *lost <= 0.0 {
                return;
            }
            let at = (rect.x + (i % w) as i32, rect.y + (i / w) as i32);
            let l = luma(*p).clamp(0.0, 1.0);
            // The highlights have less of it, unless asked for.
            let much = 1.0 - (1.0 - n.highlights) * ((l - 0.5) * 2.0).max(0.0);
            let much = n.amount * much * lost * 0.6 * p[3];
            let grey = speck(n.kind, at, n, 11);
            for (k, c) in p.iter_mut().take(3).enumerate() {
                let own = speck(n.kind, at, n, 23 + k as u32 * 13);
                *c = (*c + (grey + (own - grey) * n.color) * much).max(0.0);
            }
        });
}
