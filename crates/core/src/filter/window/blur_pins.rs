//! The pins of Blur Gallery, and how much blur each of them asks for.

use serde::{Deserialize, Serialize};

pub type Spot = (f32, f32);

/// A pin with a blur of its own; between pins it goes over gradually.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub at: Spot,
    pub blur: f32,
}

/// Sharp inside, blurred outside.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Iris {
    pub at: Spot,
    pub radius: (f32, f32),
    /// Clockwise, in radians.
    pub angle: f32,
    /// From an ellipse (0) to a box (1).
    pub square: f32,
    /// How far out, as a share of the radius, the blur begins.
    pub inner: f32,
    pub blur: f32,
}

/// Sharp in a band, blurred on both sides of it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tilt {
    pub at: Spot,
    pub angle: f32,
    /// From the middle to where the blur begins, and to where it is full.
    pub band: f32,
    pub full: f32,
    pub blur: f32,
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Iris {
    /// How far out a place is: 1 on the outline.
    pub fn out(&self, p: Spot) -> f32 {
        let (dx, dy) = (p.0 - self.at.0, p.1 - self.at.1);
        let (sin, cos) = self.angle.sin_cos();
        let u = ((dx * cos + dy * sin) / self.radius.0.max(1.0)).abs();
        let v = ((dy * cos - dx * sin) / self.radius.1.max(1.0)).abs();
        // A curve between an ellipse and a box.
        let n = 2.0 / (1.0 - 0.9 * self.square.clamp(0.0, 1.0));
        (u.powf(n) + v.powf(n)).powf(1.0 / n)
    }

    pub(super) fn share(&self, p: Spot) -> f32 {
        let inner = self.inner.clamp(0.0, 0.99);
        smooth((self.out(p) - inner) / (1.0 - inner))
    }
}

impl Tilt {
    /// How far a place is from the middle line, with its side as the sign.
    pub fn off(&self, p: Spot) -> f32 {
        let (sin, cos) = self.angle.sin_cos();
        (p.1 - self.at.1) * cos - (p.0 - self.at.0) * sin
    }

    pub(super) fn share(&self, p: Spot) -> f32 {
        let wide = (self.full - self.band).max(1.0);
        smooth((self.off(p).abs() - self.band) / wide)
    }
}
