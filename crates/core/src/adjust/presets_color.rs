//! Ready-made settings for Exposure, Hue/Saturation, Black & White and
//! Channel Mixer, and what their Auto buttons work out. All of them are
//! Photogon's own.

use super::bright::{BRIGHTNESS, CONTRAST, LEGACY};
use super::hue_sat::{LIMITS, range_weight};
use super::{Adjustment, Histogram};
use crate::color::{luma, rgb_to_hsl};

/// Reds, yellows, greens, cyans, blues and magentas of a new Black & White.
pub const GRAY_MIX: [i32; 6] = [40, 60, 40, 60, 20, 80];

pub fn gray_mix(mix: [i32; 6]) -> Adjustment {
    Adjustment::BlackWhite {
        weights: [mix[0], mix[2], mix[4]],
        others: Some([mix[1], mix[3], mix[5]]),
        tint: None,
    }
}

fn hue([hue, saturation, lightness]: [i32; 3], colorize: bool) -> Adjustment {
    Adjustment::HueSaturation {
        hue,
        saturation,
        lightness,
        colorize,
        ranges: None,
        limits: None,
    }
}

fn one_range(master: [i32; 3], at: usize, shift: [i32; 3]) -> Adjustment {
    let mut made = hue(master, false);
    if let Adjustment::HueSaturation { ranges, .. } = &mut made {
        let mut all = [[0; 3]; 6];
        all[at] = shift;
        *ranges = Some(Box::new(all));
    }
    made
}

fn mixer(red: [i32; 4], green: [i32; 4], blue: [i32; 4]) -> Adjustment {
    Adjustment::ChannelMixer {
        mono: false,
        rows: [red, green, blue, [40, 40, 20, 0]],
        inks: None,
    }
}

fn mono(gray: [i32; 4]) -> Adjustment {
    Adjustment::ChannelMixer {
        mono: true,
        rows: [[100, 0, 0, 0], [0, 100, 0, 0], [0, 0, 100, 0], gray],
        inks: None,
    }
}

fn exposure(stops: f32) -> Adjustment {
    Adjustment::Exposure {
        stops,
        offset: 0.0,
        gamma: 1.0,
    }
}

/// The settings to choose from for the kind of adjustment `a` is, the
/// default first. Empty if it has none here.
pub fn color_presets(a: &Adjustment) -> Vec<(&'static str, Adjustment)> {
    match a {
        Adjustment::Exposure { .. } => vec![
            ("Default", exposure(0.0)),
            ("Two Stops Darker", exposure(-2.0)),
            ("One Stop Darker", exposure(-1.0)),
            ("One Stop Lighter", exposure(1.0)),
            ("Two Stops Lighter", exposure(2.0)),
        ],
        Adjustment::HueSaturation { .. } => vec![
            ("Default", hue([0, 0, 0], false)),
            ("Blueprint", hue([214, -30, 0], true)),
            ("Less Saturation", hue([0, -30, 0], false)),
            ("More Saturation", hue([0, 18, 0], false)),
            ("Much More Saturation", hue([0, 40, 0], false)),
            ("Old Print", hue([0, -42, 6], false)),
            ("Sepia Toned", hue([34, -50, 0], true)),
            ("Stronger Reds", one_range([0, 0, 0], 0, [0, 35, 0])),
            ("Stronger Yellows", one_range([0, 0, 0], 1, [0, 35, 0])),
            ("Deeper Blues", one_range([0, 0, 0], 4, [0, 25, -20])),
        ],
        Adjustment::BlackWhite { .. } => vec![
            ("Default", gray_mix(GRAY_MIX)),
            ("Blue Filter", gray_mix([0, 0, 10, 110, 110, 110])),
            ("Darker", gray_mix([20, 40, 20, 40, 0, 60])),
            ("Green Filter", gray_mix([10, 110, 110, 110, 10, 10])),
            (
                "High Contrast Red",
                gray_mix([125, 125, -10, -10, -40, 115]),
            ),
            ("Infrared Look", gray_mix([-20, 220, 140, 60, -60, -60])),
            ("Lighter", gray_mix([60, 80, 60, 80, 45, 100])),
            ("Even Gray", gray_mix([100, 100, 100, 100, 100, 100])),
            ("Red Filter", gray_mix([110, 110, 10, 0, 0, 110])),
            ("Yellow Filter", gray_mix([110, 110, 100, 60, 0, 60])),
        ],
        Adjustment::ChannelMixer { .. } => vec![
            (
                "Default",
                mixer([100, 0, 0, 0], [0, 100, 0, 0], [0, 0, 100, 0]),
            ),
            ("Gray, Blue Filter", mono([0, 10, 90, 0])),
            ("Gray, Green Filter", mono([10, 85, 5, 0])),
            ("Gray, Infrared Look", mono([-60, 190, -30, 0])),
            ("Gray, Orange Filter", mono([60, 40, 0, 0])),
            ("Gray, Red Filter", mono([95, 5, 0, 0])),
            ("Gray, Yellow Filter", mono([40, 58, 2, 0])),
            (
                "Swap Red and Blue",
                mixer([0, 0, 100, 0], [0, 100, 0, 0], [100, 0, 0, 0]),
            ),
        ],
        _ => Vec::new(),
    }
}

/// The value below which `share` of the pixels lie.
fn quantile(counts: &[u32; 256], share: f64) -> f32 {
    let total: u64 = counts.iter().map(|&c| u64::from(c)).sum();
    let mut sum = 0;
    for (i, &c) in counts.iter().enumerate() {
        sum += u64::from(c);
        if sum as f64 >= total as f64 * share {
            return i as f32;
        }
    }
    255.0
}

/// Brightness and contrast that bring the middle of the picture near middle
/// gray and spread flat pictures.
pub fn auto_brightness(h: &Histogram, legacy: bool) -> (i32, i32) {
    let (low, middle, high) = (
        quantile(&h[0], 0.02),
        quantile(&h[0], 0.5),
        quantile(&h[0], 0.98),
    );
    let flat = (225.0 - (high - low)).max(-30.0);
    let (most, least) = if legacy {
        (LEGACY, -LEGACY)
    } else {
        (CONTRAST.1, CONTRAST.0)
    };
    let contrast = (flat * 0.4).round() as i32;
    let limit = if legacy { LEGACY } else { BRIGHTNESS };
    // Halfway: a dark picture is often meant to be dark.
    let brightness = ((118.0 - middle) * 0.5).round() as i32;
    (brightness.clamp(-limit, limit), contrast.clamp(least, most))
}

/// A gray mix in which the colours the picture has come out clearly apart:
/// light ones lighter, dark ones darker than the usual mix makes them.
pub fn auto_gray_mix(pixels: impl Iterator<Item = [f32; 3]>) -> [i32; 6] {
    let (mut light, mut much) = ([0.0f32; 6], [0.0f32; 6]);
    let (mut all, mut count) = (0.0f32, 0.0f32);
    for [r, g, b] in pixels {
        let (h, s, _) = rgb_to_hsl(r, g, b);
        let (y, colored) = (luma(r, g, b), r.max(g).max(b) - r.min(g).min(b));
        all += y;
        count += 1.0;
        if s > 0.0 {
            for i in 0..6 {
                let w = range_weight(h * 360.0, LIMITS[i]) * colored;
                light[i] += y * w;
                much[i] += w;
            }
        }
    }
    let mean = all / count.max(1.0);
    std::array::from_fn(|i| {
        if much[i] < count * 0.002 {
            return GRAY_MIX[i];
        }
        let apart = light[i] / much[i] - mean;
        (GRAY_MIX[i] + (apart * 160.0).round() as i32).clamp(-60, 180)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_differs_from_the_default() {
        let kinds = [
            exposure(0.0),
            hue([0; 3], false),
            gray_mix(GRAY_MIX),
            mono([0; 4]),
        ];
        for kind in kinds {
            let all = color_presets(&kind);
            assert_eq!(all[0].0, "Default");
            for (i, (name, a)) in all.iter().enumerate() {
                let same = all.iter().filter(|(n, b)| n == name || b == a).count();
                assert_eq!(same, 1, "{i} {name}");
            }
        }
    }

    #[test]
    fn auto_lightens_a_dark_flat_picture() {
        let mut h: Histogram = Box::new([[0; 256]; 5]);
        (30..90).for_each(|v| h[0][v] = 10);
        let (brightness, contrast) = auto_brightness(&h, false);
        assert!(brightness > 20 && contrast > 40, "{brightness} {contrast}");
    }

    #[test]
    fn auto_mix_parts_the_colors_of_the_picture() {
        let sky = [0.55, 0.75, 1.0];
        let earth = [0.4, 0.2, 0.1];
        let mix = auto_gray_mix([sky, earth].into_iter());
        assert!(mix[4] > GRAY_MIX[4], "the light blue gets lighter: {mix:?}");
        assert!(mix[0] < GRAY_MIX[0], "the dark red gets darker: {mix:?}");
        assert_eq!(mix[5], GRAY_MIX[5], "no magenta to go by");
    }
}
