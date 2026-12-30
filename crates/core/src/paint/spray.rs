//! The Airbrush tip: a cone of spray, with drops in it.

use super::BrushSettings;
use super::dab::Dab;
use super::special::{Tuft, disc};

impl Tuft {
    pub(super) fn spray(&mut self, brush: &BrushSettings, dab: &Dab, n: u32, out: &mut [f32]) {
        let a = brush.airbrush;
        let half = n as f32 / 2.0;
        let lean = dab.pen.lean().unwrap_or(0.0) * a.distortion.clamp(0.0, 1.0);
        let towards = dab.pen.towards().unwrap_or(0.0) - dab.angle;
        let (sin, cos) = towards.sin_cos();
        let long = 1.0 + 1.6 * lean;
        let hard = brush.hardness.clamp(0.0, 1.0);
        for (i, slot) in out.iter_mut().enumerate() {
            let x = ((i as u32 % n) as f32 + 0.5 - half) / half * long;
            let y = ((i as u32 / n) as f32 + 0.5 - half) / half * long;
            // Leaning, the spray falls long and thins out on the far side.
            let (p, q) = (x * cos + y * sin, y * cos - x * sin);
            let far = ((p + 0.6 * lean) / long + 0.3 * lean).max(-1.0);
            let r = (p / long).hypot(q);
            let mut v = if r >= 1.0 {
                0.0
            } else {
                let t = ((1.0 - r) / (1.0 - hard * 0.95)).min(1.0);
                t * t * (3.0 - 2.0 * t) * (1.0 - 0.5 * lean * far.max(0.0))
            };
            if a.granularity > 0.0 && v > 0.0 {
                let grain = self.rng.unit() * 2.0 * v;
                v += (grain - v) * a.granularity.clamp(0.0, 1.0);
            }
            *slot = v.clamp(0.0, 1.0);
        }
        let drops = a.drops.clamp(0.0, 200.0) * a.spatter.clamp(0.0, 1.0).sqrt() * 0.5;
        // A share of a drop is a chance of one.
        let drops = (drops + self.rng.unit()) as usize;
        for _ in 0..drops {
            let (r, t) = (self.rng.unit().sqrt() * 0.95, self.rng.unit());
            let (s, c) = (t * std::f32::consts::TAU).sin_cos();
            let size = a.spatter.clamp(0.0, 1.0) * (0.3 + 0.7 * self.rng.unit()) * 0.5;
            disc(out, n, (r * c, r * s), size, 0.4 + 0.6 * self.rng.unit());
        }
    }
}
