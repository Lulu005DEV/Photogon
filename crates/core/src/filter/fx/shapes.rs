//! Shapes for aperture and shape blurs, and sample points spread over them.

use std::f32::consts::{PI, TAU};

pub const NAMES: &[&str] = &[
    "Circle", "Triangle", "Square", "Diamond", "Pentagon", "Hexagon", "Heptagon", "Octagon",
    "Star", "Heart",
];

/// Radius of a regular polygon's edge at `angle`, for a circle of radius 1
/// that touches its corners.
fn polygon(sides: f32, angle: f32) -> f32 {
    let wedge = TAU / sides;
    let local = angle.rem_euclid(wedge) - wedge / 2.0;
    (PI / sides).cos() / local.cos()
}

/// Whether a point (in units of the shape's radius) lies inside the shape,
/// turned by `turn` radians.
pub fn inside(shape: usize, turn: f32, x: f32, y: f32) -> bool {
    let rho = x.hypot(y);
    if rho > 1.0 {
        return false;
    }
    let angle = y.atan2(x) - turn;
    match shape {
        0 => true,
        // Square and diamond are four-sided; the diamond is turned a quarter.
        1 => rho <= polygon(3.0, angle + PI / 2.0),
        2 => rho <= polygon(4.0, angle + PI / 4.0),
        3 => rho <= polygon(4.0, angle),
        4..=7 => rho <= polygon((shape + 1) as f32, angle + PI / 2.0),
        8 => {
            // Five points: the edge runs between an outer and an inner radius.
            let wedge = TAU / 5.0;
            let t = ((angle + PI / 2.0).rem_euclid(wedge) / wedge - 0.5).abs() * 2.0;
            rho <= 0.4 + 0.6 * t
        }
        _ => {
            // A heart curve, scaled to fit the unit circle.
            let (u, v) = (x * 1.25, -y * 1.25 + 0.1);
            (u * u + v * v - 1.0).powi(3) - u * u * v * v * v <= 0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The share of a 2 by 2 square the shape covers, measured on a grid.
    fn share(shape: usize) -> f32 {
        let n = 200;
        let hits = (0..n * n)
            .filter(|i| {
                let x = (i % n) as f32 / n as f32 * 2.0 - 1.0;
                let y = (i / n) as f32 / n as f32 * 2.0 - 1.0;
                inside(shape, 0.0, x, y)
            })
            .count();
        hits as f32 / (n * n) as f32
    }

    #[test]
    fn each_shape_covers_the_area_its_outline_should() {
        // Circle, triangle, square, diamond, pentagon, hexagon, heptagon,
        // octagon, star, heart, as a share of the square around the unit circle.
        let expected = [0.785, 0.325, 0.5, 0.5, 0.594, 0.65, 0.68, 0.707, 0.35, 0.5];
        for (shape, want) in expected.iter().enumerate() {
            let got = share(shape);
            assert!((got - want).abs() < 0.12, "shape {shape}: {got} vs {want}");
        }
    }

    #[test]
    fn a_shape_with_a_tip_up_reaches_the_top_but_not_the_bottom() {
        // Triangle and star have a point at the top of the picture.
        assert!(inside(1, 0.0, 0.0, -0.95));
        assert!(!inside(1, 0.0, 0.0, 0.95));
        assert!(inside(8, 0.0, 0.0, -0.95));
        assert!(!inside(8, 0.0, 0.0, 0.95));
    }
}
