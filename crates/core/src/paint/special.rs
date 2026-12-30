//! Drawing the tips that change while they paint: bristles, points that wear
//! off, and spray. Each dab gets a small picture of its own.

use super::BrushSettings;
use super::dab::Dab;
use super::mask_image::Mask;
use super::parts::TipKind;
use super::rng::Rng;
use super::tips::{Bundle, Point};

/// The largest side such a picture gets; beyond it is drawn larger.
const MOST: u32 = 600;

/// What a special tip remembers from dab to dab.
#[derive(Clone, Debug)]
pub struct Tuft {
    /// Where each bristle stands, how long it is, and how much paint is on it.
    pub(super) bristles: Vec<[f32; 4]>,
    /// How much of a point has worn off, 0 to 1.
    pub wear: f32,
    pub(super) rng: Rng,
}

fn canvas(size: f32) -> (u32, Vec<f32>) {
    let n = (size.ceil() as u32 + 2).clamp(4, MOST);
    (n, vec![0.0; (n * n) as usize])
}

/// Adds a soft disc; coordinates from -1 to 1.
pub(super) fn disc(out: &mut [f32], n: u32, (u, v): (f32, f32), radius: f32, much: f32) {
    let half = n as f32 / 2.0;
    let (cx, cy) = (half + u * half, half + v * half);
    let r = (radius * half).max(0.5);
    let range = |c: f32| {
        let low = (c - r - 1.0).floor().max(0.0) as u32;
        let high = (c + r + 1.0).ceil().clamp(0.0, n as f32) as u32;
        low..high
    };
    for y in range(cy) {
        for x in range(cx) {
            let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
            let c = (r - d + 0.5).clamp(0.0, 1.0) * much;
            let slot = &mut out[(y * n + x) as usize];
            *slot += (1.0 - *slot) * c;
        }
    }
}

impl Tuft {
    /// `None` for tips that stay the same.
    pub fn new(brush: &BrushSettings, wear: f32) -> Option<Self> {
        let special = matches!(
            brush.tip,
            TipKind::Bristle | TipKind::Erodible | TipKind::Airbrush
        );
        if !special {
            return None;
        }
        let mut rng = Rng::new(brush.seed ^ 0x5EED);
        // The bristles stand where they stand, whatever the stroke.
        let mut own = Rng::new(77);
        let b = brush.bristle;
        let count = 8 + (b.bristles.clamp(0.0, 1.0) * 150.0) as usize;
        let mut bristles = Vec::with_capacity(count);
        for i in 0..count {
            // Evenly over the disc, with some disorder.
            let r = ((i as f32 + 0.5) / count as f32).sqrt();
            let a = i as f32 * 2.399_963;
            let (mut u, mut v) = (r * a.cos(), r * a.sin());
            u += own.signed() * 0.08;
            v += own.signed() * 0.08;
            let flat = if b.shape.is_flat() { 0.3 } else { 1.0 };
            let long = match b.shape {
                Bundle::RoundPoint | Bundle::FlatPoint => 1.0 - r,
                Bundle::RoundCurve | Bundle::FlatCurve => 1.0 - 0.6 * r * r,
                Bundle::RoundAngle | Bundle::FlatAngle => 0.5 + 0.5 * u,
                _ => 1.0,
            };
            if matches!(b.shape, Bundle::RoundFan | Bundle::FlatFan) {
                v *= 0.3;
            }
            bristles.push([u * 0.9, v * 0.9 * flat, long, 0.45 + 0.55 * own.unit()]);
        }
        let _ = rng.unit();
        Some(Self {
            bristles,
            wear: wear.clamp(0.0, 1.0),
            rng,
        })
    }

    /// The tip for one dab, turned already.
    pub fn picture(&mut self, brush: &BrushSettings, dab: &Dab) -> Option<Mask> {
        let (n, mut out) = canvas(dab.size);
        match brush.tip {
            TipKind::Bristle => self.bundle(brush, dab, n, &mut out),
            TipKind::Erodible => self.point(brush, dab, n, &mut out),
            _ => self.spray(brush, dab, n, &mut out),
        }
        let data = out.iter().map(|v| (v * 255.0 + 0.5) as u8).collect();
        Mask::new(n, n, data)
    }

    fn bundle(&self, brush: &BrushSettings, dab: &Dab, n: u32, out: &mut [f32]) {
        let b = brush.bristle;
        let loose = (1.0 - b.stiffness.clamp(0.0, 1.0)) * (b.length / 1.5).clamp(0.3, 2.5);
        let pressure = dab.pen.pressure.clamp(0.02, 1.0);
        let spread = 0.75 + 0.35 * loose * pressure;
        // They trail behind the hand, and lean where the brush leans.
        let (dy, dx) = dab.direction.unwrap_or(0.0).sin_cos();
        let trail = dab.direction.map_or(0.0, |_| 0.28 * loose);
        let lean = dab.pen.tilt.unwrap_or((0.0, 0.0));
        // Into the picture's own turning.
        let (sin, cos) = dab.angle.sin_cos();
        let turned = |x: f32, y: f32| (x * cos + y * sin, y * cos - x * sin);
        let radius = (b.thickness.clamp(0.01, 2.0) * 0.09).max(0.6 / dab.size.max(1.0));
        for [u, v, long, paint] in &self.bristles {
            // A shorter one touches only when pressed harder.
            let touch = ((pressure - (1.0 - long) * 0.9) * 4.0).clamp(0.0, 1.0);
            if touch <= 0.0 {
                continue;
            }
            let much = trail * (0.4 + 0.6 * paint);
            let off = turned(-dx * much + lean.0 * 0.3, -dy * much + lean.1 * 0.3);
            let at = (u * spread + off.0, v * spread + off.1);
            disc(out, n, at, radius, paint * touch);
        }
    }

    /// The point meets the paper as far up as it is worn off and pressed in.
    fn point(&mut self, brush: &BrushSettings, dab: &Dab, n: u32, out: &mut [f32]) {
        let e = brush.erodible;
        let pressure = dab.pen.pressure.clamp(0.0, 1.0);
        let soft = e.softness.clamp(0.0, 1.0);
        self.wear = (self.wear + soft * pressure * brush.spacing.min(1.0) * 0.02).min(1.0);
        let deep = 0.12 + self.wear * 0.88 + pressure * 0.06;
        let half = n as f32 / 2.0;
        let lean = dab.pen.tilt.unwrap_or((0.0, 0.0));
        let (sin, cos) = dab.angle.sin_cos();
        let lean = (lean.0 * cos + lean.1 * sin, lean.1 * cos - lean.0 * sin);
        for (i, slot) in out.iter_mut().enumerate() {
            let u = ((i as u32 % n) as f32 + 0.5 - half) / half;
            let v = ((i as u32 / n) as f32 + 0.5 - half) / half;
            let r = u.hypot(v);
            let (up, inside) = match e.shape {
                Point::Point => (r, r <= 1.0),
                Point::Round => (r * r, r <= 1.0),
                Point::Flat => (v.abs() * 1.6, u.abs() <= 0.96 && v.abs() <= 0.62),
                // Its end is flat, so all of it touches from the start.
                Point::Square => (0.0, u.abs().max(v.abs()) <= 0.98),
                Point::Triangle => {
                    let t = (v * 1.3 + 0.1).max(u.abs() * 1.6 - v * 0.9 - 0.1);
                    (t.max(0.0), t <= 0.98)
                }
            };
            if !inside {
                continue;
            }
            // On the side it leans to it touches earlier.
            let up = up - (lean.0 * u + lean.1 * v) * 0.6;
            let edge = 0.08 + 0.25 * soft;
            *slot = ((deep - up) / edge + 0.5).clamp(0.0, 1.0);
        }
    }
}
