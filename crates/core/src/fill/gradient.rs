//! A gradient laid over a box (a layer's bounds or the canvas).

use serde::{Deserialize, Serialize};

use super::ramp::ColorRamp;
use crate::depth::Px;
use crate::geom::IRect;
use crate::paint::gradient::GradientShape;
use crate::space::{Own, Rgb, Space};

fn full() -> f32 {
    100.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GradientFill {
    pub ramp: ColorRamp,
    #[serde(default)]
    pub shape: GradientShape,
    /// Degrees anticlockwise from pointing right.
    #[serde(default)]
    pub angle: f32,
    /// Percent of the box the gradient spans.
    #[serde(default = "full")]
    pub scale: f32,
    #[serde(default)]
    pub reverse: bool,
    /// Moves the centre, in percent of the box's width and height.
    #[serde(default)]
    pub offset: (f32, f32),
    /// A little noise to hide banding.
    #[serde(default)]
    pub dither: bool,
}

impl Default for GradientFill {
    fn default() -> Self {
        Self {
            ramp: ColorRamp::default(),
            shape: GradientShape::Linear,
            angle: 90.0,
            scale: 100.0,
            reverse: false,
            offset: (0.0, 0.0),
            dither: false,
        }
    }
}

/// A point on the canvas.
type Spot = (f32, f32);

impl GradientFill {
    /// Position along the ramp (0..1) of canvas point `p`, for a box `bounds`.
    pub fn position(&self, bounds: IRect, p: (f32, f32)) -> f32 {
        let (a, b) = self.line(bounds);
        let t = self.shape.position(a, b, p);
        if self.reverse { 1.0 - t } else { t }
    }

    /// The line the gradient runs along in a box `bounds`: where it starts
    /// and where it ends.
    pub fn line(&self, bounds: IRect) -> (Spot, Spot) {
        let (w, h) = (bounds.w.max(1) as f32, bounds.h.max(1) as f32);
        let c = (
            bounds.x as f32 + w / 2.0 + self.offset.0 / 100.0 * w,
            bounds.y as f32 + h / 2.0 + self.offset.1 / 100.0 * h,
        );
        let (sin, cos) = self.angle.to_radians().sin_cos();
        // Screen y points down, so "anticlockwise" flips the sine.
        let dir = (cos, -sin);
        let reach = span((w, h), (sin, cos)) * (self.scale / 100.0).max(0.001);
        let shift = |k: f32| (c.0 + dir.0 * k, c.1 + dir.1 * k);
        match self.shape {
            GradientShape::Linear => (shift(-reach), shift(reach)),
            _ => (c, shift(reach)),
        }
    }

    /// The same gradient laid along the line from `a` to `b`.
    pub fn along(self, bounds: IRect, a: Spot, b: Spot) -> Self {
        let (w, h) = (bounds.w.max(1) as f32, bounds.h.max(1) as f32);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy).max(0.01);
        let angle = (-dy).atan2(dx);
        let (c, half) = match self.shape {
            GradientShape::Linear => (((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), length / 2.0),
            _ => (a, length),
        };
        let whole = span((w, h), angle.sin_cos());
        Self {
            angle: angle.to_degrees(),
            scale: half / whole * 100.0,
            offset: (
                (c.0 - bounds.x as f32 - w / 2.0) / w * 100.0,
                (c.1 - bounds.y as f32 - h / 2.0) / h * 100.0,
            ),
            ..self
        }
    }

    /// The gradient's pixels for canvas `rect`, measured against `bounds`.
    pub fn render(&self, rect: IRect, bounds: IRect) -> Vec<Px> {
        self.render_own::<Rgb>(&Own::default(), rect, bounds)
    }

    /// The same in a picture's own values.
    pub fn render_own<S: Space>(&self, own: &Own, rect: IRect, bounds: IRect) -> Vec<S::Px> {
        let table = self.ramp.table_own::<S>(own);
        let last = (table.len() - 1) as f32;
        let mut out = Vec::with_capacity(rect.area());
        for y in 0..rect.h {
            for x in 0..rect.w {
                // Photoshop measures from a pixel's corner, not its middle.
                let p = ((rect.x + x) as f32, (rect.y + y) as f32);
                let t = self.position(bounds, p);
                let mut px = table[(t * last).round() as usize];
                if self.dither {
                    let (cx, cy) = (rect.x + x, rect.y + y);
                    let noise = (cx * 7 + cy * 13).rem_euclid(16) as f32 / 16.0 - 0.47;
                    for &c in S::COLORS {
                        px[c] = (px[c] + noise / 255.0).clamp(0.0, 1.0);
                    }
                }
                out.push(px);
            }
        }
        out
    }
}

/// How far a gradient at 100% reaches from its centre in a box of this size:
/// to where a line at its angle leaves the box.
fn span((w, h): (f32, f32), (sin, cos): (f32, f32)) -> f32 {
    let across = w / cos.abs().max(1e-6);
    let down = h / sin.abs().max(1e-6);
    across.min(down) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vertical_linear_gradient_runs_from_top_to_bottom() {
        let g = GradientFill {
            angle: 270.0,
            ..GradientFill::default()
        };
        let b = IRect::new(0, 0, 10, 100);
        assert!(g.position(b, (5.0, 0.5)) < 0.02);
        assert!(g.position(b, (5.0, 99.5)) > 0.98);
        assert!((g.position(b, (5.0, 50.0)) - 0.5).abs() < 0.01);
        let up = GradientFill {
            angle: 90.0,
            ..GradientFill::default()
        };
        assert!(up.position(b, (5.0, 0.5)) > 0.98);
    }

    #[test]
    fn a_gradient_laid_along_a_line_starts_and_ends_on_it() {
        let b = IRect::new(0, 0, 640, 420);
        for (shape, _) in GradientShape::ALL {
            for (from, to) in [
                ((100.0, 50.0), (500.0, 300.0)),
                ((500.0, 300.0), (480.0, 90.0)),
                ((320.0, 210.0), (321.0, 210.0)),
                ((-200.0, 900.0), (1500.0, -40.0)),
            ] {
                let g = GradientFill {
                    shape,
                    ..GradientFill::default()
                }
                .along(b, from, to);
                let (a, z) = g.line(b);
                let near = |p: (f32, f32), q: (f32, f32)| (p.0 - q.0).hypot(p.1 - q.1) < 0.05;
                assert!(near(a, from) && near(z, to), "{shape:?} {a:?} {z:?}");
                if shape != GradientShape::Angle {
                    assert!(g.position(b, from) < 0.01 && g.position(b, to) > 0.98);
                }
            }
        }
    }

    #[test]
    fn dithering_moves_a_value_by_less_than_a_step() {
        let b = IRect::new(0, 0, 64, 4);
        let plain = GradientFill::default();
        let rough = GradientFill {
            dither: true,
            ..plain.clone()
        };
        let (p, r) = (plain.render(b, b), rough.render(b, b));
        assert_ne!(p, r);
        let most = |a: &Px, c: &Px| (0..3).map(|k| (a[k] - c[k]).abs()).fold(0.0, f32::max);
        assert!(p.iter().zip(&r).all(|(a, c)| most(a, c) < 0.6 / 255.0));
    }

    #[test]
    fn reverse_and_radial() {
        let b = IRect::new(0, 0, 100, 100);
        let radial = GradientFill {
            shape: GradientShape::Radial,
            ..GradientFill::default()
        };
        assert!(radial.position(b, (50.0, 50.0)) < 0.01);
        assert!(radial.position(b, (0.0, 0.0)) > 0.99);
        let flipped = GradientFill {
            reverse: true,
            ..radial
        };
        assert!(flipped.position(b, (50.0, 50.0)) > 0.99);
    }
}
