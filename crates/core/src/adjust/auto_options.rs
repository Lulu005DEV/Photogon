//! What the Auto button of Levels and Curves does, by Photoshop's options:
//! four ways to find the ends of the tones, neutral midtones, the colors that
//! shadows, midtones and highlights go to, and how much is cut off. Adobe
//! describes the options and not the sums, so the sums are Photogon's own.

use serde::{Deserialize, Serialize};

use super::color::luma;
use super::{LevelsChannel, LevelsSet};
use crate::color::Rgba8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Way {
    /// The same ends for all channels: Auto Contrast.
    Monochromatic,
    /// Each channel its own: Auto Tone.
    #[default]
    PerChannel,
    /// From the average of the darkest and of the lightest pixels: Auto Color.
    DarkAndLight,
    /// The same ends for all, and the middle brought to a middle brightness.
    Brightness,
}

impl Way {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Monochromatic, "Enhance Monochromatic Contrast"),
        (Self::PerChannel, "Enhance Per Channel Contrast"),
        (Self::DarkAndLight, "Find Dark & Light Colors"),
        (Self::Brightness, "Enhance Brightness and Contrast"),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoOptions {
    pub way: Way,
    /// Brings colors that are nearly gray to gray.
    pub snap: bool,
    pub shadows: Rgba8,
    pub midtones: Rgba8,
    pub highlights: Rgba8,
    /// Percent of the pixels cut off at the dark and at the light end.
    pub clip: [f32; 2],
}

impl Default for AutoOptions {
    fn default() -> Self {
        Self {
            way: Way::default(),
            snap: false,
            shadows: [0, 0, 0, 255],
            midtones: [128, 128, 128, 255],
            highlights: [255; 4],
            clip: [0.1, 0.1],
        }
    }
}

/// The value below which `share` of the sorted `values` lies.
fn at(sorted: &[f32], share: f32) -> f32 {
    let last = sorted.len().saturating_sub(1);
    let i = (sorted.len() as f32 * share.clamp(0.0, 1.0)) as usize;
    sorted.get(i.min(last)).copied().unwrap_or(0.0)
}

fn sorted(values: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut all: Vec<f32> = values.map(|v| v.clamp(0.0, 1.0)).collect();
    all.sort_by(f32::total_cmp);
    all
}

fn mean<'a>(pixels: impl Iterator<Item = &'a [f32; 3]>) -> Option<[f32; 3]> {
    let (mut sum, mut n) = ([0.0f64; 3], 0.0f64);
    for p in pixels {
        (0..3).for_each(|i| sum[i] += f64::from(p[i]));
        n += 1.0;
    }
    (n > 0.0).then(|| sum.map(|v| (v / n) as f32))
}

/// The ends each channel is cut at, 0 to 1.
fn ends(pixels: &[[f32; 3]], o: &AutoOptions) -> [[f32; 3]; 2] {
    let [low, high] = o.clip.map(|c| (c / 100.0).clamp(0.0, 0.5));
    match o.way {
        Way::PerChannel => {
            let all = [0, 1, 2].map(|i| sorted(pixels.iter().map(|p| p[i])));
            [
                [0, 1, 2].map(|i| at(&all[i], low)),
                [0, 1, 2].map(|i| at(&all[i], 1.0 - high)),
            ]
        }
        Way::Monochromatic | Way::Brightness => {
            let all = sorted(pixels.iter().map(|p| luma(*p)));
            [[at(&all, low); 3], [at(&all, 1.0 - high); 3]]
        }
        Way::DarkAndLight => {
            let all = sorted(pixels.iter().map(|p| luma(*p)));
            // The pixels up to the cut and as many again, averaged.
            let (dark, light) = (at(&all, low * 2.0), at(&all, 1.0 - high * 2.0));
            let darkest = mean(pixels.iter().filter(|p| luma(**p) <= dark));
            let lightest = mean(pixels.iter().filter(|p| luma(**p) >= light));
            [darkest.unwrap_or([0.0; 3]), lightest.unwrap_or([1.0; 3])]
        }
    }
}

/// Levels that do what Auto promises for these pixels, 0 to 1 each.
pub fn auto_plan(pixels: &[[f32; 3]], o: &AutoOptions) -> LevelsSet {
    let mut all = [LevelsChannel::default(); 5];
    if pixels.is_empty() {
        return all;
    }
    let [dark, light] = ends(pixels, o);
    let span = |i: usize| (light[i] - dark[i]).max(1.0 / 255.0);
    let laid = |p: &[f32; 3], i: usize| ((p[i] - dark[i]) / span(i)).clamp(0.0, 1.0);
    // What has to become the midtone color: nearly gray pixels, or in one of
    // the ways the average brightness.
    let gray = o.snap.then(|| {
        let near = pixels.iter().filter(|p| {
            let v = [laid(p, 0), laid(p, 1), laid(p, 2)];
            let (low, high) = (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]));
            high - low < 0.12 && (0.2..0.8).contains(&((low + high) / 2.0))
        });
        mean(near).map(|m| [laid(&m, 0), laid(&m, 1), laid(&m, 2)])
    });
    let bright = (o.way == Way::Brightness).then(|| {
        let sum: f64 = pixels.iter().map(|p| f64::from(luma(*p))).sum();
        let m = (sum / pixels.len() as f64) as f32;
        [((m - dark[0]) / span(0)).clamp(0.02, 0.98); 3]
    });
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    for i in 0..3 {
        let c = &mut all[i + 1];
        c.black = byte(dark[i]).min(254);
        c.white = byte(light[i]).max(c.black + 1);
        (c.out_black, c.out_white) = (o.shadows[i], o.highlights[i]);
        let mut wanted = f32::from(o.midtones[i]) / 255.0;
        let from = match (gray.flatten(), bright) {
            (Some(g), _) => {
                // Gray stays as light as it is, moved by the chosen color.
                wanted += (g[0] + g[1] + g[2]) / 3.0 - 128.0 / 255.0;
                g[i]
            }
            (None, Some(b)) => b[i],
            (None, None) => 0.5,
        };
        let (from, to) = (from.clamp(0.02, 0.98), wanted.clamp(0.02, 0.98));
        let plain = (o.midtones[i] == 128) && gray.flatten().is_none() && bright.is_none();
        if !plain {
            c.gamma = (from.ln() / to.ln()).clamp(0.4, 2.5);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A warm ramp from 0.2 to 0.8, blue lower throughout.
    fn warm() -> Vec<[f32; 3]> {
        (0..1000)
            .map(|i| {
                let v = 0.2 + 0.6 * i as f32 / 999.0;
                [v, v * 0.95, v * 0.9]
            })
            .collect()
    }

    fn put(all: &LevelsSet, p: [f32; 3]) -> [f32; 3] {
        [0, 1, 2].map(|i| {
            let c = all[i + 1];
            let span = f32::from(c.white - c.black);
            let t = ((p[i] * 255.0 - f32::from(c.black)) / span).clamp(0.0, 1.0);
            let (low, high) = (f32::from(c.out_black), f32::from(c.out_white));
            (low + t.powf(1.0 / c.gamma) * (high - low)) / 255.0
        })
    }

    #[test]
    fn the_first_two_ways_differ_in_what_they_do_to_a_cast() {
        let o = |way| AutoOptions {
            way,
            ..AutoOptions::default()
        };
        let one = auto_plan(&warm(), &o(Way::Monochromatic));
        assert_eq!((one[1].black, one[1].white), (one[3].black, one[3].white));
        let each = auto_plan(&warm(), &o(Way::PerChannel));
        assert!(each[3].white < each[1].white, "blue has less to give");
        let p = put(&each, [0.5, 0.475, 0.45]);
        assert!((p[0] - p[2]).abs() < 0.02, "the cast is gone: {p:?}");
    }

    #[test]
    fn target_colors_are_where_the_ends_go() {
        let o = AutoOptions {
            way: Way::DarkAndLight,
            shadows: [10, 12, 30, 255],
            highlights: [250, 240, 230, 255],
            ..AutoOptions::default()
        };
        let all = auto_plan(&warm(), &o);
        let (dark, light) = (put(&all, [0.0; 3]), put(&all, [1.0; 3]));
        assert!((dark[2] * 255.0 - 30.0).abs() < 0.6);
        assert!((light[1] * 255.0 - 240.0).abs() < 0.6);
    }

    #[test]
    fn neutral_midtones_lose_a_faint_cast_and_dark_pictures_get_lighter() {
        let faint: Vec<[f32; 3]> = (0..1000)
            .map(|i| {
                let v = i as f32 / 999.0;
                [v, v, v.powf(1.15)]
            })
            .collect();
        let o = AutoOptions {
            snap: true,
            way: Way::Monochromatic,
            ..AutoOptions::default()
        };
        let p = put(&auto_plan(&faint, &o), [0.5, 0.5, 0.5f32.powf(1.15)]);
        assert!((p[0] - p[2]).abs() < 0.012, "{p:?}");
        let dark: Vec<[f32; 3]> = (0..1000).map(|i| [(i as f32 / 999.0).powi(3); 3]).collect();
        let o = AutoOptions {
            way: Way::Brightness,
            ..AutoOptions::default()
        };
        assert!(put(&auto_plan(&dark, &o), [0.2; 3])[0] > 0.3);
    }
}
