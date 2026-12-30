//! The area of like colour round a point, for the Magic Wand, the Paint
//! Bucket and the Magic Eraser.

use serde::{Deserialize, Serialize};

use crate::composite::render_look;
use crate::depth::Px;
use crate::doc::Document;
use crate::segment::exact::{exact_edge, smoothed};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FloodSettings {
    /// Largest per-channel difference from the clicked colour (0..255).
    pub tolerance: u8,
    /// Only pixels connected to the clicked one.
    pub contiguous: bool,
    /// Compare against the composite instead of the active layer.
    pub all_layers: bool,
    /// The side of the square of pixels whose average is looked for.
    #[serde(default = "one")]
    pub sample: u32,
    /// Pixels on the edge are chosen by as much as they hold of what is
    /// inside. Where both sides look alike the steps are smoothed.
    #[serde(default)]
    pub smooth: bool,
}

fn one() -> u32 {
    1
}

impl Default for FloodSettings {
    fn default() -> Self {
        Self {
            tolerance: 32,
            contiguous: true,
            all_layers: false,
            sample: 1,
            smooth: false,
        }
    }
}

pub(crate) fn matches(a: Px, b: Px, tolerance: u8) -> bool {
    // Fully transparent pixels are equal whatever their hidden colour.
    if a[3] <= 0.0 && b[3] <= 0.0 {
        return true;
    }
    let limit = f32::from(tolerance) / 255.0 + 1e-6;
    (0..4).all(|i| (a[i] - b[i]).abs() <= limit)
}

/// Canvas-sized mask (0 or 255) of the pixels a click at `seed` selects.
pub fn flood_mask(doc: &Document, seed: (i32, i32), settings: FloodSettings) -> Option<Vec<u8>> {
    let canvas = doc.canvas();
    if !canvas.contains(seed.0, seed.1) {
        return None;
    }
    let pixels = if settings.all_layers {
        render_look(doc, canvas)
    } else {
        doc.layer_shown(doc.active_layer()?, canvas)
    };
    let (w, h) = (canvas.w as usize, canvas.h as usize);
    let start = seed.1 as usize * w + seed.0 as usize;
    let target = average(&pixels, (w, h), seed, settings.sample);
    let hit = |i: usize| matches(pixels[i], target, settings.tolerance);
    let mut mask = vec![0u8; w * h];
    if !settings.contiguous {
        for (i, m) in mask.iter_mut().enumerate() {
            *m = if hit(i) { 255 } else { 0 };
        }
        return Some(finished(mask, &pixels, (w, h), settings));
    }
    let mut stack = vec![start];
    mask[start] = 255;
    while let Some(i) = stack.pop() {
        let (x, y) = (i % w, i / w);
        let neighbours = [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ];
        for n in neighbours.into_iter().flatten() {
            if mask[n] == 0 && hit(n) {
                mask[n] = 255;
                stack.push(n);
            }
        }
    }
    Some(finished(mask, &pixels, (w, h), settings))
}

/// The average of the `side` × `side` pixels around `seed`.
fn average(pixels: &[Px], (w, h): (usize, usize), seed: (i32, i32), side: u32) -> Px {
    let reach = (side.clamp(1, 101) / 2) as i32;
    let (mut sum, mut count) = ([0.0f32; 4], 0.0f32);
    for y in (seed.1 - reach).max(0)..=(seed.1 + reach).min(h as i32 - 1) {
        for x in (seed.0 - reach).max(0)..=(seed.0 + reach).min(w as i32 - 1) {
            let p = pixels[y as usize * w + x as usize];
            (0..4).for_each(|i| sum[i] += p[i]);
            count += 1.0;
        }
    }
    sum.map(|v| v / count.max(1.0))
}

/// How far from the edge pixels may be mixed from both sides, in steps.
const BAND: u8 = 2;

/// The mask with its exact edge, where that is asked for.
fn finished(
    mask: Vec<u8>,
    pixels: &[Px],
    size: (usize, usize),
    settings: FloodSettings,
) -> Vec<u8> {
    if !settings.smooth {
        return mask;
    }
    let on: Vec<bool> = mask.iter().map(|m| *m > 0).collect();
    // Times the coverage, so that clear pixels have no color.
    let thick = |i: usize| {
        let [r, g, b, a] = pixels[i];
        [r * a, g * a, b * a, a]
    };
    let share = exact_edge(thick, &on, size, BAND, |i| smoothed(&on, size, i));
    share.iter().map(|v| (v * 255.0).round() as u8).collect()
}
