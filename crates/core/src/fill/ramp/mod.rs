//! A colour ramp: colours (with their own opacity) at positions from 0 to 1.

mod edit;
mod noise;
mod table;
#[cfg(test)]
mod tests;

pub use noise::{Noise, NoiseModel};

use serde::{Deserialize, Serialize};

use super::mixing::{Method, centred, weights};
use super::spline;
use crate::color::{Rgba8, to_f32};
use crate::depth::Px;

/// Entries of a ramp's table. Fine enough for 16-bit pictures to look smooth.
const TABLE: usize = 1024;

fn half() -> f32 {
    0.5
}

fn is_half(v: &f32) -> bool {
    *v == 0.5
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    /// 0.0 to 1.0.
    pub pos: f32,
    /// The stop's alpha is its opacity at that position, unless the ramp has
    /// opacity stops of its own.
    pub color: Rgba8,
    /// Where between this stop and the next the two are mixed half and half.
    #[serde(default = "half", skip_serializing_if = "is_half")]
    pub mid: f32,
}

impl Stop {
    pub fn new(pos: f32, color: Rgba8) -> Self {
        Self {
            pos,
            color,
            mid: 0.5,
        }
    }
}

/// An opacity stop: how solid the ramp is at a place, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clear {
    pub pos: f32,
    pub opacity: f32,
    #[serde(default = "half", skip_serializing_if = "is_half")]
    pub mid: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColorRamp {
    /// Kept sorted by position, at least two.
    pub stops: Vec<Stop>,
    /// Opacity stops apart from the colours; without them each colour carries
    /// its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clear: Vec<Clear>,
    #[serde(default)]
    pub method: Method,
    /// Percent. Ramps from before 0.3.1 have none.
    #[serde(default)]
    pub smooth: f32,
    /// Rolled instead of drawn. The stops are colors like it then, for
    /// programs that do not know this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noise: Option<Noise>,
}

impl ColorRamp {
    /// A ramp through `stops`, mixed the plain way.
    pub fn of(stops: Vec<Stop>) -> Self {
        Self {
            stops,
            clear: Vec::new(),
            method: Method::Classic,
            smooth: 0.0,
            noise: None,
        }
    }

    pub fn rolled(noise: Noise) -> Self {
        Self {
            noise: Some(noise),
            ..Self::of(noise.stops())
        }
    }

    pub fn two(from: Rgba8, to: Rgba8) -> Self {
        Self::of(vec![Stop::new(0.0, from), Stop::new(1.0, to)])
    }

    /// The same ramp mixed the way new gradients are: Perceptual and smooth.
    pub fn modern(self) -> Self {
        Self {
            method: Method::Perceptual,
            smooth: 100.0,
            ..self
        }
    }

    /// Black to white.
    pub fn grey() -> Self {
        Self::two([0, 0, 0, 255], [255, 255, 255, 255])
    }

    /// Keeps the stops valid: sorted, in range, and at least two of them.
    pub fn tidy(&mut self) {
        for s in &mut self.stops {
            s.pos = s.pos.clamp(0.0, 1.0);
        }
        self.stops.sort_by(|a, b| a.pos.total_cmp(&b.pos));
        self.clear
            .iter_mut()
            .for_each(|c| c.pos = c.pos.clamp(0.0, 1.0));
        self.clear.sort_by(|a, b| a.pos.total_cmp(&b.pos));
        if self.stops.len() < 2 {
            self.stops = Self::grey().stops;
        }
    }

    /// The colour at `t` (0..1) as a straight-alpha pixel.
    pub fn at(&self, t: f32) -> Px {
        let t = t.clamp(0.0, 1.0);
        let curve = (self.method == Method::Smooth).then(|| spline::trace(&self.stops));
        self.sample(t, curve.as_deref())
    }

    fn sample(&self, t: f32, curve: Option<&[(f32, [f32; 3])]>) -> Px {
        if let Some(noise) = &self.noise {
            return noise.at(t);
        }
        let places = self.stops.iter().map(|s| (s.pos, s.mid));
        let Some((near, mut weights)) = around(places, t, self.smooth) else {
            return [0.0; 4];
        };
        let four = near.map(|i| to_f32(self.stops[i].color));
        let alpha = self.weigh(t, four.map(|c| c[3]), &mut weights);
        let [r, g, b] = match curve {
            Some(curve) => spline::at(curve, t),
            None => self
                .method
                .joined(four.map(|c| [c[0], c[1], c[2]]), weights),
        };
        [r, g, b, alpha]
    }

    /// How solid the ramp is at `t`, where it comes from stops this solid. A
    /// colour counts for as much as it shows, so fading to a transparent stop
    /// keeps the hue.
    fn weigh(&self, t: f32, solid: [f32; 4], weights: &mut [f32; 4]) -> f32 {
        if !self.clear.is_empty() {
            return self.opacity(t);
        }
        if solid.iter().all(|a| *a == solid[0]) {
            return solid[0];
        }
        let sum: f32 = weights.iter().zip(solid).map(|(w, a)| w * a).sum();
        let alpha = sum.clamp(solid[1].min(solid[2]), solid[1].max(solid[2]));
        if alpha > 1e-6 && sum > 1e-6 {
            for (w, a) in weights.iter_mut().zip(solid) {
                *w *= a / sum;
            }
        }
        alpha
    }

    /// How solid the ramp is at `t`, by its opacity stops.
    fn opacity(&self, t: f32) -> f32 {
        let places = self.clear.iter().map(|c| (c.pos, c.mid));
        around(places, t, self.smooth).map_or(1.0, |(near, weights)| {
            let own = near.map(|i| self.clear[i].opacity);
            let sum: f32 = own.iter().zip(weights).map(|(o, w)| o * w).sum();
            sum.clamp(own[1].min(own[2]), own[1].max(own[2]))
        })
    }

    /// The opacity stops, read off the colours when there are none.
    pub fn opacity_stops(&self) -> Vec<Clear> {
        if !self.clear.is_empty() {
            return self.clear.clone();
        }
        let own = |s: &Stop| Clear {
            pos: s.pos,
            opacity: f32::from(s.color[3]) / 255.0,
            mid: s.mid,
        };
        let mut all: Vec<Clear> = self.stops.iter().map(own).collect();
        if all.windows(2).all(|w| w[0].opacity == w[1].opacity) {
            // One opacity throughout needs no more than its two ends.
            all.truncate(2);
            for (c, pos) in all.iter_mut().zip([0.0, 1.0]) {
                (c.pos, c.mid) = (pos, 0.5);
            }
        }
        all
    }
}

/// Four stops in a row by index, `t` between the two in the middle, and what
/// each counts for there. At the ends of the ramp the last one comes twice.
fn around(
    places: impl ExactSizeIterator<Item = (f32, f32)>,
    t: f32,
    smooth: f32,
) -> Option<([usize; 4], [f32; 4])> {
    let last = places.len().checked_sub(1)?;
    let (i, j, u) = between(places, t)?;
    if i == j {
        return Some(([i; 4], [0.0, 1.0, 0.0, 0.0]));
    }
    let near = [i.saturating_sub(1), i, j, (j + 1).min(last)];
    Some((near, weights(u, smooth)))
}

/// The two stops `t` lies between (by index) and how far along it is.
fn between(places: impl Iterator<Item = (f32, f32)>, t: f32) -> Option<(usize, usize, f32)> {
    let mut last: Option<(usize, f32, f32)> = None;
    for (i, (pos, mid)) in places.enumerate() {
        if pos > t || (pos >= t && last.is_some_and(|l| l.1 < pos)) {
            return Some(last.map_or((i, i, 0.0), |(k, from, half)| {
                (k, i, centred((t - from) / (pos - from).max(1e-6), half))
            }));
        }
        last = Some((i, pos, mid));
    }
    last.map(|(i, ..)| (i, i, 0.0))
}

impl Default for ColorRamp {
    fn default() -> Self {
        Self::grey()
    }
}
