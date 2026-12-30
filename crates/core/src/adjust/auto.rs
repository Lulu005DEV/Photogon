//! Auto Tone, Auto Contrast, Auto Color and Equalize, worked out from a
//! histogram. Adobe's rules for the Auto commands are not published, so these
//! are plain versions: clip a little off each end, and (for colour) bring the
//! channel averages together.

use super::color::{Function, luma};
use super::{Adjustment, Histogram, LevelsChannel};

/// Share of pixels clipped at each end.
const CLIP: f32 = 0.001;

/// The values that clip `CLIP` of the pixels at each end.
fn ends(counts: &[u32; 256]) -> (u8, u8) {
    let total: u64 = counts.iter().map(|&c| u64::from(c)).sum();
    let edge = (total as f32 * CLIP) as u64;
    let (mut low, mut sum) = (0usize, 0u64);
    while low < 255 && sum + u64::from(counts[low]) <= edge {
        sum += u64::from(counts[low]);
        low += 1;
    }
    let (mut high, mut sum) = (255usize, 0u64);
    while high > low && sum + u64::from(counts[high]) <= edge {
        sum += u64::from(counts[high]);
        high -= 1;
    }
    (low as u8, high.max(low + 1).min(255) as u8)
}

fn stretch(black: u8, white: u8, gamma: f32) -> LevelsChannel {
    LevelsChannel {
        black,
        white,
        gamma,
        ..LevelsChannel::default()
    }
}

fn levels(all: LevelsChannel, rgb: [LevelsChannel; 3]) -> Adjustment {
    Adjustment::Levels([all, rgb[0], rgb[1], rgb[2], LevelsChannel::default()])
}

/// One shared black and white point, so colours keep their balance.
pub fn auto_contrast(h: &Histogram) -> Adjustment {
    let (black, white) = ends(&h[0]);
    levels(stretch(black, white, 1.0), [LevelsChannel::default(); 3])
}

/// Each channel gets its own black and white point.
pub fn auto_tone(h: &Histogram) -> Adjustment {
    levels(
        LevelsChannel::default(),
        std::array::from_fn(|i| {
            let (black, white) = ends(&h[i + 1]);
            stretch(black, white, 1.0)
        }),
    )
}

/// Like Auto Tone, then each channel's midtone is moved so the three
/// averages meet, which removes an overall colour cast.
pub fn auto_color(h: &Histogram) -> Adjustment {
    let spans: [(u8, u8); 3] = std::array::from_fn(|i| ends(&h[i + 1]));
    let mean = |i: usize| {
        let total: f32 = h[i + 1].iter().map(|&c| c as f32).sum::<f32>().max(1.0);
        let sum: f32 = h[i + 1]
            .iter()
            .enumerate()
            .map(|(v, &c)| v as f32 * c as f32)
            .sum();
        let (b, w) = (f32::from(spans[i].0), f32::from(spans[i].1));
        ((sum / total - b) / (w - b).max(1.0)).clamp(0.02, 0.98)
    };
    let means: [f32; 3] = std::array::from_fn(mean);
    let target = means.iter().sum::<f32>() / 3.0;
    levels(
        LevelsChannel::default(),
        std::array::from_fn(|i| {
            let gamma = (means[i].ln() / target.ln()).clamp(0.5, 2.0);
            stretch(spans[i].0, spans[i].1, gamma)
        }),
    )
}

/// Spreads the brightness values evenly over the whole range.
pub fn equalize(h: &Histogram) -> Adjustment {
    let total: u64 = h[0].iter().map(|&c| u64::from(c)).sum();
    let mut seen = 0u64;
    let first = h[0].iter().position(|&c| c > 0).unwrap_or(0);
    let floor = u64::from(h[0][first]);
    let table = h[0]
        .iter()
        .map(|&c| {
            seen += u64::from(c);
            let span = total.saturating_sub(floor).max(1);
            (seen.saturating_sub(floor) * 255 / span).min(255) as u8
        })
        .collect();
    Adjustment::Equalize { table }
}

/// Moves each pixel's brightness through the table and keeps its colour.
pub(super) fn equalizer(table: Vec<u8>) -> Function {
    Box::new(move |p| {
        let l = luma(p);
        if l < 1e-4 || table.len() != 256 {
            return p;
        }
        let x = l.clamp(0.0, 1.0) * 255.0;
        let i = (x as usize).min(254);
        let (a, b) = (f32::from(table[i]), f32::from(table[i + 1]));
        let target = (a + (b - a) * (x - i as f32)) / 255.0;
        p.map(|v| (v * target / l).clamp(0.0, 1.0))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_range(low: usize, high: usize) -> Histogram {
        let mut h: Histogram = Box::new([[0; 256]; 5]);
        for v in low..=high {
            h.iter_mut().for_each(|c| c[v] = 100);
        }
        h
    }

    #[test]
    fn auto_contrast_stretches_a_narrow_range_to_the_ends() {
        let Adjustment::Levels(l) = auto_contrast(&flat_range(60, 180)) else {
            panic!("not levels");
        };
        assert_eq!((l[0].black, l[0].white), (60, 180));
    }

    #[test]
    fn auto_tone_works_per_channel() {
        let mut h = flat_range(0, 255);
        h[1] = [0; 256];
        (30..=200).for_each(|v| h[1][v] = 10);
        let Adjustment::Levels(l) = auto_tone(&h) else {
            panic!("not levels");
        };
        assert_eq!((l[1].black, l[1].white, l[2].black), (30, 200, 0));
    }

    #[test]
    fn auto_color_pulls_a_warm_cast_back() {
        let mut h = flat_range(0, 255);
        h[1] = [0; 256]; // red piles up in the highlights
        (100..=255).for_each(|v| h[1][v] = 10 + v as u32 / 4);
        let Adjustment::Levels(l) = auto_color(&h) else {
            panic!("not levels");
        };
        // Gamma below 1 darkens the midtones, which is what too much red needs.
        assert!(l[1].gamma < 1.0, "red gamma {}", l[1].gamma);
    }

    #[test]
    fn equalize_spreads_a_narrow_ramp_over_the_range() {
        let f = equalizer(match equalize(&flat_range(100, 140)) {
            Adjustment::Equalize { table } => table,
            _ => Vec::new(),
        });
        let (dark, light) = (f([100.0 / 255.0; 3])[0], f([140.0 / 255.0; 3])[0]);
        assert!(dark < 0.05 && light > 0.95, "{dark} {light}");
    }
}
