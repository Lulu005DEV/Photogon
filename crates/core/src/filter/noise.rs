//! Adding noise and removing it with a median filter.

use rayon::prelude::*;

use super::Image;
use super::fx::util::random;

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
