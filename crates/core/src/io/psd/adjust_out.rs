//! Adjustment settings to PSD adjustment layers.

use ag_psd::psd::*;

use super::Warnings;
use super::adjust_more::{black_white, gradient_map, hue_saturation};
use super::adjust_new_out as new;
use crate::adjust::{Adjustment, LevelsChannel, hue_sat};
use crate::fill::ColorRamp;

fn levels(c: &LevelsChannel) -> LevelsAdjustmentChannel {
    LevelsAdjustmentChannel {
        shadow_input: f64::from(c.black),
        highlight_input: f64::from(c.white),
        shadow_output: f64::from(c.out_black),
        highlight_output: f64::from(c.out_white),
        midtone_input: f64::from(c.gamma),
    }
}

fn curve(points: &[(u8, u8)]) -> CurvesAdjustmentChannel {
    // The file has room for a few points only, not for a curve drawn by hand.
    crate::adjust::curve_drawn::pointed(points)
        .iter()
        .map(|&(input, output)| CurvesPoint {
            input: f64::from(input),
            output: f64::from(output),
        })
        .collect()
}

fn balance(values: [i32; 3]) -> ColorBalanceValues {
    ColorBalanceValues {
        cyan_red: f64::from(values[0]),
        magenta_green: f64::from(values[1]),
        yellow_blue: f64::from(values[2]),
    }
}

/// Returns the PSD form, noting settings that can only be approximated.
pub fn adjustment(settings: &Adjustment, layer: &str, warnings: &mut Warnings) -> AdjustmentLayer {
    use AdjustmentLayer as Psd;
    let number = |v: i32| Some(f64::from(v));
    match settings {
        &Adjustment::BrightnessContrast {
            brightness,
            contrast,
            legacy,
        } => Psd::Brightness(BrightnessAdjustment {
            brightness: number(brightness),
            contrast: number(contrast),
            use_legacy: Some(legacy),
            ..BrightnessAdjustment::default()
        }),
        Adjustment::Levels(c) => Psd::Levels(LevelsAdjustment {
            rgb: Some(levels(&c[0])),
            red: Some(levels(&c[1])),
            green: Some(levels(&c[2])),
            blue: Some(levels(&c[3])),
            ..LevelsAdjustment::default()
        }),
        Adjustment::Curves(c) => Psd::Curves(CurvesAdjustment {
            rgb: Some(curve(&c[0])),
            red: Some(curve(&c[1])),
            green: Some(curve(&c[2])),
            blue: Some(curve(&c[3])),
            ..CurvesAdjustment::default()
        }),
        &Adjustment::Exposure {
            stops,
            offset,
            gamma,
        } => Psd::Exposure(ExposureAdjustment {
            exposure: Some(f64::from(stops)),
            offset: Some(f64::from(offset)),
            gamma: Some(f64::from(gamma)),
            ..ExposureAdjustment::default()
        }),
        &Adjustment::Vibrance {
            vibrance,
            saturation,
        } => Psd::Vibrance(VibranceAdjustment {
            vibrance: number(vibrance),
            saturation: number(saturation),
        }),
        Adjustment::HueSaturation {
            hue,
            saturation,
            lightness,
            colorize,
            ranges,
            limits,
        } => Psd::HueSaturation(hue_saturation(
            *hue,
            *saturation,
            *lightness,
            *colorize,
            ranges.as_deref(),
            limits.as_deref().unwrap_or(&hue_sat::LIMITS),
        )),
        &Adjustment::ColorBalance {
            shadows,
            midtones,
            highlights,
            keep_luminosity,
        } => Psd::ColorBalance(ColorBalanceAdjustment {
            shadows: Some(balance(shadows)),
            midtones: Some(balance(midtones)),
            highlights: Some(balance(highlights)),
            preserve_luminosity: Some(keep_luminosity),
        }),
        &Adjustment::BlackWhite {
            weights,
            others,
            tint,
        } => Psd::BlackAndWhite(black_white(weights, others, tint)),
        &Adjustment::PhotoFilter {
            colour,
            density,
            keep_luminosity,
        } => Psd::PhotoFilter(new::photo_filter(colour, density, keep_luminosity)),
        Adjustment::ChannelMixer { mono, rows, .. } => {
            Psd::ChannelMixer(new::channel_mixer(*mono, rows))
        }
        Adjustment::SelectiveColor { relative, shifts } => {
            Psd::SelectiveColor(new::selective_color(*relative, shifts))
        }
        Adjustment::ColorLookup(lookup) => Psd::ColorLookup(new::color_lookup(lookup)),
        Adjustment::Light(l) => {
            warnings.layer("Light is saved as an approximate Curves", layer);
            let points = [0u8, 26, 51, 77, 102, 128, 153, 179, 204, 230, 255];
            let points: Vec<(u8, u8)> = points.map(|v| (v, l.gray(v))).to_vec();
            Psd::Curves(CurvesAdjustment {
                rgb: Some(curve(&points)),
                ..CurvesAdjustment::default()
            })
        }
        Adjustment::ColorVibrance(v) => {
            if (v.temperature, v.tint) != (0, 0) {
                warnings.layer(
                    "Temperature and Tint are left out; the rest is saved as Vibrance",
                    layer,
                );
            }
            Psd::Vibrance(VibranceAdjustment {
                vibrance: number(v.vibrance),
                saturation: number(v.saturation),
            })
        }
        Adjustment::ReplaceColor(_)
        | Adjustment::Equalize { .. }
        | Adjustment::MatchColor(_)
        | Adjustment::ClarityDehaze(_)
        | Adjustment::Grain(_) => {
            warnings.layer(
                "Photoshop has no adjustment layer for this; a neutral one is saved",
                layer,
            );
            Psd::Brightness(new::neutral())
        }
        Adjustment::Desaturate => {
            warnings.layer("Desaturate is saved as an approximate Black & White", layer);
            Psd::BlackAndWhite(black_white([30, 59, 11], None, None))
        }
        Adjustment::GradientMap { dark, light, ramp } => {
            let ramp = ramp
                .clone()
                .unwrap_or_else(|| ColorRamp::two(*dark, *light));
            Psd::GradientMap(gradient_map(&ramp))
        }
        Adjustment::Invert => Psd::Invert(InvertAdjustment),
        &Adjustment::Threshold { level } => Psd::Threshold(ThresholdAdjustment {
            level: Some(f64::from(level)),
        }),
        &Adjustment::Posterize { levels } => Psd::Posterize(PosterizeAdjustment {
            levels: Some(f64::from(levels)),
        }),
    }
}
