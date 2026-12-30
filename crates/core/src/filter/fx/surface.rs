//! Surfaces under a picture, and the light that falls on them.

use super::noisefn::value as value_noise;
use super::paper::step;
use super::spec::Param;

/// The surfaces a texture can be: names as in the lists of the filters.
pub const SURFACES: &[&str] = &["Brick", "Burlap", "Canvas", "Sandstone"];

/// How high a surface is at a place, 0 to 1.
pub fn surface(kind: usize, x: f32, y: f32) -> f32 {
    match kind {
        0 => {
            let row = (y / 14.0).floor();
            let along = x + if row.rem_euclid(2.0) < 1.0 { 0.0 } else { 16.0 };
            let (a, b) = (along.rem_euclid(32.0), y.rem_euclid(14.0));
            let edge = a.min(32.0 - a).min(b.min(14.0 - b));
            step(0.4, 2.4, edge) * (0.86 + 0.14 * value_noise(x / 3.0, y / 3.0, 5))
        }
        1 | 2 => {
            // Threads over and under each other; burlap is coarser and uneven.
            let size = if kind == 1 { 6.0 } else { 4.0 };
            let uneven = if kind == 1 { 2.2 } else { 0.5 };
            let n = value_noise(x / 9.0, y / 9.0, 3) * uneven;
            let (a, b) = ((x + n) / size, (y - n) / size);
            let over = (a.floor() + b.floor()).rem_euclid(2.0) < 1.0;
            let round = |t: f32| (std::f32::consts::PI * t.rem_euclid(1.0)).sin();
            if over {
                round(b) * 0.9
            } else {
                round(a) * 0.72
            }
        }
        _ => {
            let fine = value_noise(x / 1.7, y / 1.7, 1);
            fine * 0.65 + value_noise(x / 5.0, y / 5.0, 2) * 0.35
        }
    }
}

/// The eight sides light can come from: names, and the way to them.
pub const LIGHTS: &[&str] = &[
    "Bottom",
    "Bottom Left",
    "Left",
    "Top Left",
    "Top",
    "Top Right",
    "Right",
    "Bottom Right",
];

pub fn toward(light: f32) -> [f32; 2] {
    let a = (light * 45.0).to_radians();
    [-a.sin(), a.cos()]
}

/// The settings that every filter with a surface has, from `v[0]` on.
pub const SURFACE_PARAMS: [Param; 5] = [
    Param::choice("Texture", SURFACES, 2),
    Param::int("Scaling (%)", 50, 200, 100),
    Param::int("Relief", 0, 50, 4),
    Param::choice("Light", LIGHTS, 4),
    Param::check("Invert", false),
];

/// How much lighter or darker light on a surface makes a place, about -1 to
/// 1. `v` starts with the texture.
pub fn shading(v: &[f32], (x, y): (i32, i32)) -> f32 {
    let (kind, scale) = (v[0] as usize, 100.0 / v[1].max(1.0));
    let [lx, ly] = toward(v[3]);
    let (x, y) = (x as f32 * scale, y as f32 * scale);
    let high = |x: f32, y: f32| surface(kind, x, y);
    // A side that faces the light falls away from it.
    let d = high(x - lx * 0.6, y - ly * 0.6) - high(x + lx * 0.6, y + ly * 0.6);
    let sign = if v[4] >= 0.5 { -1.0 } else { 1.0 };
    (sign * d * v[2] / 32.0).clamp(-1.0, 1.0)
}
