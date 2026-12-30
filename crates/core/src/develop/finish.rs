//! The last touches: vignette and grain, on the picture as it is cut.

use super::space::smooth;

/// What the picture is multiplied by (or lifted to white by, above 0) at a
/// place, where `u` and `v` run from -1 to 1. `s`: amount, midpoint,
/// roundness, feather, highlights.
pub fn vignette(c: [f32; 3], (u, v): (f32, f32), shape: f32, s: &[f32; 5]) -> [f32; 3] {
    if s[0] == 0.0 {
        return c;
    }
    let round = s[2] / 100.0;
    // From a rounded box through the ellipse of the picture to a circle.
    let (x, y) = if round > 0.0 {
        let (sx, sy) = if shape > 1.0 {
            (shape, 1.0)
        } else {
            (1.0, 1.0 / shape)
        };
        (
            u.abs() * (1.0 + (sx - 1.0) * round),
            v.abs() * (1.0 + (sy - 1.0) * round),
        )
    } else {
        (u.abs(), v.abs())
    };
    let p = if round < 0.0 { 2.0 - round * 6.0 } else { 2.0 };
    let r = (x.powf(p) + y.powf(p)).powf(1.0 / p);
    let from = 0.25 + s[1] / 100.0 * 0.85;
    let soft = 0.02 + s[3] / 100.0 * 1.1;
    let dark = smooth(from - soft * 0.5, from + soft * 0.5, r) * s[0].abs() / 100.0;
    if s[0] > 0.0 {
        return c.map(|v| v + (1.0 - v) * dark);
    }
    let y = c[0].max(c[1]).max(c[2]);
    let kept = s[4] / 100.0 * smooth(0.6, 1.0, y);
    let by = 1.0 - dark * (1.0 - kept);
    c.map(|v| v * by)
}

fn hash(x: i32, y: i32, salt: u32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add(salt.wrapping_mul(2_246_822_519));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    // Two together lie closer to the middle.
    let one = |v: u32| (v & 0xffff) as f32 / 65535.0;
    one(h) + one(h >> 16) - 1.0
}

fn specks(x: f32, y: f32, salt: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (smooth(0.0, 1.0, x - x0), smooth(0.0, 1.0, y - y0));
    let g = |i: i32, j: i32| hash(x0 as i32 + i, y0 as i32 + j, salt);
    let top = g(0, 0) + (g(1, 0) - g(0, 0)) * fx;
    let low = g(0, 1) + (g(1, 1) - g(0, 1)) * fx;
    top + (low - top) * fy
}

/// Grain at a pixel of the full size: the same speck at the same place at
/// every zoom. `s`: amount, size, roughness.
pub fn grain(c: [f32; 3], x: f32, y: f32, s: &[f32; 3]) -> [f32; 3] {
    if s[0] <= 0.0 {
        return c;
    }
    let size = 0.7 + s[1] / 100.0 * 4.0;
    let rough = s[2] / 100.0;
    let fine = specks(x / size, y / size, 1);
    let broad = specks(x / size / 2.7, y / size / 2.7, 2);
    let v = fine * (1.0 - 0.45 * rough) + broad * 0.75 * rough;
    let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let middle = 0.35 + 0.65 * (4.0 * l * (1.0 - l)).clamp(0.0, 1.0);
    let add = v * s[0] / 100.0 * 0.28 * middle;
    c.map(|k| (k + add).clamp(0.0, 1.0))
}
