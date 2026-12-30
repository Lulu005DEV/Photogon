//! Reducing colours with error diffusion, and turning gray into black and white.

use super::palette::Palette;
use crate::color::luma;
use crate::depth::Px;

/// How Bitmap mode decides black from white.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BitmapMethod {
    /// Brighter than the level (0..1) is white.
    Threshold(f32),
    /// An 8×8 ordered pattern.
    Pattern,
    /// Floyd–Steinberg error diffusion.
    Diffusion,
}

const BAYER: [[u8; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

/// Replaces each pixel's colour with black or white. Alpha is made opaque.
pub fn bitmap(pixels: &mut [Px], width: usize, method: BitmapMethod) {
    let mut gray: Vec<f32> = pixels.iter().map(|p| luma(p[0], p[1], p[2])).collect();
    let white: Vec<bool> = match method {
        BitmapMethod::Threshold(level) => gray.iter().map(|&g| g > level).collect(),
        BitmapMethod::Pattern => gray
            .iter()
            .enumerate()
            .map(|(i, &g)| {
                let cell = BAYER[(i / width) % 8][(i % width) % 8];
                g > (f32::from(cell) + 0.5) / 64.0
            })
            .collect(),
        BitmapMethod::Diffusion => diffuse(&mut gray, width),
    };
    for (p, w) in pixels.iter_mut().zip(white) {
        let v = if w { 1.0 } else { 0.0 };
        *p = [v, v, v, 1.0];
    }
}

fn diffuse(gray: &mut [f32], width: usize) -> Vec<bool> {
    let mut out = vec![false; gray.len()];
    for i in 0..gray.len() {
        let white = gray[i] > 0.5;
        out[i] = white;
        let error = gray[i] - if white { 1.0 } else { 0.0 };
        spread(gray, i, width, error, |v, d| *v += d);
    }
    out
}

/// Floyd–Steinberg: hands out `error` to the four neighbours not yet visited.
fn spread<T>(buf: &mut [T], i: usize, width: usize, error: f32, add: impl Fn(&mut T, f32)) {
    let (x, below) = (i % width, i + width);
    let mut give = |at: usize, weight: f32| {
        if let Some(v) = buf.get_mut(at) {
            add(v, error * weight);
        }
    };
    if x + 1 < width {
        give(i + 1, 7.0 / 16.0);
        give(below + 1, 1.0 / 16.0);
    }
    if x > 0 {
        give(below - 1, 3.0 / 16.0);
    }
    give(below, 5.0 / 16.0);
}

/// Moves every colour to the palette. Pixels become fully opaque or fully
/// transparent (half or more counts as opaque). `dither` diffuses the error.
pub fn indexed(pixels: &mut [Px], width: usize, palette: &Palette, dither: bool) {
    let mut error = vec![[0.0f32; 3]; pixels.len()];
    for i in 0..pixels.len() {
        if pixels[i][3] < 0.5 {
            pixels[i] = [0.0; 4];
            continue;
        }
        let want = [0, 1, 2].map(|c| (pixels[i][c] + error[i][c]).clamp(0.0, 1.0));
        let key = want.map(|v| (v * 255.0 + 0.5) as u8);
        let found = palette.colors()[if dither {
            palette.nearest_quick(key)
        } else {
            palette.nearest(key)
        }];
        let chosen = found.map(|v| f32::from(v) / 255.0);
        if dither {
            for c in 0..3 {
                spread(&mut error, i, width, want[c] - chosen[c], |v, d| v[c] += d);
            }
        }
        pixels[i] = [chosen[0], chosen[1], chosen[2], 1.0];
    }
}
