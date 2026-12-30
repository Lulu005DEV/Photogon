//! The built-in skies for Sky Replacement (basic): a vertical colour gradient
//! with soft, made-up clouds. They are drawn here, not photographed, so they
//! look like painted backdrops.

use super::image::Image;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyPreset {
    Clear,
    Sunset,
    Overcast,
    Dusk,
}

type Stops = &'static [(f32, [f32; 3])];

impl SkyPreset {
    pub const ALL: [Self; 4] = [Self::Clear, Self::Sunset, Self::Overcast, Self::Dusk];

    pub fn label(self) -> &'static str {
        match self {
            Self::Clear => "Clear blue",
            Self::Sunset => "Sunset",
            Self::Overcast => "Overcast",
            Self::Dusk => "Dusk",
        }
    }

    /// Colours from the top of the sky to the horizon.
    fn stops(self) -> Stops {
        match self {
            Self::Clear => &[(0.0, [0.12, 0.34, 0.78]), (1.0, [0.62, 0.8, 0.95])],
            Self::Sunset => &[
                (0.0, [0.16, 0.2, 0.45]),
                (0.55, [0.85, 0.42, 0.35]),
                (1.0, [1.0, 0.76, 0.42]),
            ],
            Self::Overcast => &[(0.0, [0.5, 0.54, 0.58]), (1.0, [0.78, 0.8, 0.82])],
            Self::Dusk => &[
                (0.0, [0.05, 0.07, 0.2]),
                (0.6, [0.25, 0.2, 0.42]),
                (1.0, [0.78, 0.5, 0.5]),
            ],
        }
    }

    /// The cloud colour and how much of the sky they cover (0 to 1).
    fn clouds(self) -> ([f32; 3], f32) {
        match self {
            Self::Clear => ([1.0, 1.0, 1.0], 0.55),
            Self::Sunset => ([1.0, 0.7, 0.55], 0.7),
            Self::Overcast => ([0.9, 0.91, 0.93], 1.0),
            Self::Dusk => ([0.5, 0.4, 0.6], 0.6),
        }
    }
}

fn gradient(stops: Stops, t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    let upper = stops
        .iter()
        .position(|s| s.0 >= t)
        .unwrap_or(stops.len() - 1);
    let (t1, c1) = stops[upper];
    let (t0, c0) = stops[upper.saturating_sub(1)];
    let f = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
    [0, 1, 2].map(|i| c0[i] + (c1[i] - c0[i]) * f)
}

fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    n ^= n >> 15;
    n = n.wrapping_mul(0x2C1B_3C6D);
    n ^= n >> 12;
    (n & 0xFFFF) as f32 / 65535.0
}

fn value_noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (ix, iy) = (ix as i32, iy as i32);
    let top = hash(ix, iy) + (hash(ix + 1, iy) - hash(ix, iy)) * sx;
    let bottom = hash(ix, iy + 1) + (hash(ix + 1, iy + 1) - hash(ix, iy + 1)) * sx;
    top + (bottom - top) * sy
}

/// Four octaves of value noise, 0 to 1.
fn cloud_noise(x: f32, y: f32) -> f32 {
    let mut sum = 0.0;
    let (mut amp, mut freq, mut norm) = (1.0, 1.0, 0.0);
    for _ in 0..4 {
        sum += amp * value_noise(x * freq, y * freq);
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

/// The preset drawn at `w` × `h`.
pub fn render_preset(preset: SkyPreset, w: usize, h: usize) -> Image {
    let (cloud, cover) = preset.clouds();
    let stops = preset.stops();
    let scale = 4.0 / w.max(h).max(1) as f32;
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let base = gradient(stops, y as f32 / h.max(1) as f32);
        for x in 0..w {
            // Clouds are stretched sideways and thin out toward the horizon.
            let n = cloud_noise(x as f32 * scale * 0.7, y as f32 * scale * 2.0);
            let thin = 1.0 - 0.5 * y as f32 / h.max(1) as f32;
            let lo = 1.0 - cover * 0.55;
            let t = ((n - lo) / 0.25).clamp(0.0, 1.0);
            let amount = t * t * (3.0 - 2.0 * t) * thin;
            px.push([0, 1, 2].map(|i| base[i] + (cloud[i] - base[i]) * amount));
        }
    }
    Image::new(w, h, px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_preset_fills_the_picture_with_a_gradient() {
        for preset in SkyPreset::ALL {
            let sky = render_preset(preset, 64, 40);
            assert_eq!(sky.px.len(), 64 * 40, "{}", preset.label());
            assert!(sky.px.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
            let (top, low) = (sky.at(0, 0), sky.at(0, 39));
            assert_ne!(top, low, "{} has no gradient", preset.label());
        }
        let clear = render_preset(SkyPreset::Clear, 64, 40);
        assert!(clear.at(5, 0)[2] > clear.at(5, 0)[0], "clear is blue");
    }
}
