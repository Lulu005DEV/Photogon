//! Adding noise and removing it with a median filter.

use rayon::prelude::*;

use super::Image;

/// A repeatable pseudo-random value in 0..1 for a position and stream, so
/// previews and the final result agree.
fn random(x: i32, y: i32, stream: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77)
        ^ stream.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// `amount` is a fraction of full scale: even noise goes that far up and down,
/// and Gaussian noise has it for its standard deviation, as in Photoshop.
pub(super) fn add(image: &Image, amount: f32, gaussian: bool, monochrome: bool) -> Vec<[f32; 4]> {
    let spread = amount;
    image
        .data
        .par_iter()
        .enumerate()
        .map(|(i, &p)| {
            let x = image.rect.x + (i % image.width) as i32;
            let y = image.rect.y + (i / image.width) as i32;
            let sample = |channel: u32| {
                let a = random(x, y, channel * 2);
                if gaussian {
                    // Box-Muller turns two uniform values into a normal one.
                    let b = random(x, y, channel * 2 + 1);
                    let r = (-2.0 * a.max(1e-7).ln()).sqrt();
                    r * (std::f32::consts::TAU * b).cos() * spread
                } else {
                    (a * 2.0 - 1.0) * spread
                }
            };
            let shared = sample(0);
            let mut out = p;
            for c in 0..3 {
                let n = if monochrome { shared } else { sample(c as u32) };
                out[c] = image.kept(p[c] + n * p[3], p[3]);
            }
            out
        })
        .collect()
}
