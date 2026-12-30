//! Ready-made settings for the Levels and Curves dialogs.

use super::{CurvePoints, CurvesSet, LevelsChannel, LevelsSet};

fn all_levels(c: LevelsChannel) -> LevelsSet {
    let mut all = LevelsSet::default();
    all[0] = c;
    all
}

fn stretched(black: u8, white: u8, gamma: f32) -> LevelsSet {
    all_levels(LevelsChannel {
        black,
        white,
        gamma,
        ..LevelsChannel::default()
    })
}

pub const LEVELS_PRESETS: [&str; 8] = [
    "Default",
    "Darker",
    "Increase Contrast 1",
    "Increase Contrast 2",
    "Increase Contrast 3",
    "Lighten Shadows",
    "Midtones Brighter",
    "Midtones Darker",
];

/// The Levels preset called `name`, or the default.
pub fn levels_preset(name: &str) -> LevelsSet {
    match name {
        "Darker" => stretched(0, 255, 0.75),
        "Increase Contrast 1" => stretched(10, 245, 1.0),
        "Increase Contrast 2" => stretched(20, 235, 1.0),
        "Increase Contrast 3" => stretched(30, 225, 1.0),
        "Lighten Shadows" => stretched(0, 255, 1.45),
        "Midtones Brighter" => stretched(0, 255, 1.25),
        "Midtones Darker" => stretched(0, 255, 0.8),
        _ => LevelsSet::default(),
    }
}

pub const CURVES_PRESETS: [&str; 8] = [
    "Default",
    "Medium Contrast",
    "Strong Contrast",
    "Lighter",
    "Darker",
    "Negative",
    "Cross Process",
    "Faded",
];

/// The Curves preset called `name`, or the default.
pub fn curves_preset(name: &str) -> CurvesSet {
    let line = || vec![(0, 0), (255, 255)];
    let combined = |points: CurvePoints| [points, line(), line(), line(), line()];
    match name {
        "Medium Contrast" => combined(vec![(0, 0), (64, 50), (192, 206), (255, 255)]),
        "Strong Contrast" => combined(vec![(0, 0), (64, 34), (192, 222), (255, 255)]),
        "Lighter" => combined(vec![(0, 0), (128, 152), (255, 255)]),
        "Darker" => combined(vec![(0, 0), (128, 104), (255, 255)]),
        "Negative" => combined(vec![(0, 255), (255, 0)]),
        "Faded" => combined(vec![(0, 40), (255, 228)]),
        "Cross Process" => [
            line(),
            vec![(0, 0), (64, 36), (192, 232), (255, 255)],
            vec![(0, 0), (128, 140), (255, 255)],
            vec![(0, 44), (255, 212)],
            line(),
        ],
        _ => [line(), line(), line(), line(), line()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_named_preset_is_known_and_the_default_changes_nothing() {
        for name in LEVELS_PRESETS.iter().skip(1) {
            assert_ne!(levels_preset(name), levels_preset("Default"), "{name}");
        }
        for name in CURVES_PRESETS.iter().skip(1) {
            assert_ne!(curves_preset(name), curves_preset("Default"), "{name}");
        }
    }

    #[test]
    fn curve_points_are_in_input_order() {
        for name in CURVES_PRESETS {
            for points in curves_preset(name) {
                assert!(points.windows(2).all(|w| w[0].0 < w[1].0), "{name}");
            }
        }
    }
}
