//! Smooth random patterns for clouds, fibres and displacement maps.

use super::util::random;

fn smooth(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Value noise in 0..1: random values on a grid, blended smoothly.
pub fn value(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (smooth(x - x0), smooth(y - y0));
    let at = |dx: i32, dy: i32| random(x0 as i32 + dx, y0 as i32 + dy, seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    top + (bottom - top) * fy
}

/// Several layers of value noise, each twice as fine and half as strong;
/// the result is in 0..1.
pub fn fractal(x: f32, y: f32, scale: f32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut weight, mut gain, mut freq) = (0.0, 0.0, 1.0, 1.0 / scale.max(1.0));
    for o in 0..octaves.max(1) {
        sum += gain * value(x * freq, y * freq, seed.wrapping_add(o * 101));
        weight += gain;
        gain *= 0.5;
        freq *= 2.0;
    }
    sum / weight
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_stays_in_range_is_smooth_and_repeats() {
        for i in 0..200 {
            let (x, y) = (i as f32 * 0.37, i as f32 * 0.11);
            let v = fractal(x, y, 8.0, 4, 3);
            assert!((0.0..=1.0).contains(&v), "{v}");
            assert_eq!(v, fractal(x, y, 8.0, 4, 3));
            assert!((value(x, y, 1) - value(x + 0.01, y, 1)).abs() < 0.05);
        }
        assert_ne!(value(5.3, 2.1, 1), value(5.3, 2.1, 2));
    }
}
