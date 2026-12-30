//! PSD adjustment layers to Photogon settings.

use ag_psd::psd::*;

use super::Warnings;
use super::adjust_in_more::{black_white, gradient_map, hue_saturation};
use super::adjust_new_in::{channel_mixer, color_lookup, photo_filter, selective_color};
use super::raw::RawLayer;
use crate::adjust::{Adjustment, LevelsChannel};

pub fn int(value: Option<f64>) -> i32 {
    value.unwrap_or(0.0).round().clamp(-1000.0, 1000.0) as i32
}

fn byte(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

fn levels(c: Option<&LevelsAdjustmentChannel>) -> LevelsChannel {
    c.map_or_else(LevelsChannel::default, |c| LevelsChannel {
        black: byte(c.shadow_input),
        white: byte(c.highlight_input),
        gamma: c.midtone_input as f32,
        out_black: byte(c.shadow_output),
        out_white: byte(c.highlight_output),
    })
}

fn curve(points: Option<&CurvesAdjustmentChannel>) -> Vec<(u8, u8)> {
    let mut out: Vec<(u8, u8)> = points
        .into_iter()
        .flatten()
        .map(|p| (byte(p.input), byte(p.output)))
        .collect();
    out.sort_by_key(|p| p.0);
    out.dedup_by_key(|p| p.0);
    if out.len() < 2 {
        out = vec![(0, 0), (255, 255)];
    }
    out
}

fn balance(v: Option<&ColorBalanceValues>) -> [i32; 3] {
    v.map_or([0; 3], |v| {
        [v.cyan_red, v.magenta_green, v.yellow_blue].map(|n| int(Some(n)))
    })
}

/// `None` when Photogon has no equivalent; the reason is added to `warnings`.
pub fn adjustment(
    source: &AdjustmentLayer,
    record: Option<&RawLayer>,
    layer: &str,
    warnings: &mut Warnings,
) -> Option<Adjustment> {
    use AdjustmentLayer as Psd;
    Some(match source {
        Psd::Brightness(b) => Adjustment::BrightnessContrast {
            brightness: int(b.brightness),
            contrast: int(b.contrast),
            legacy: b.use_legacy == Some(true),
        },
        Psd::Levels(l) => Adjustment::Levels([
            levels(l.rgb.as_ref()),
            levels(l.red.as_ref()),
            levels(l.green.as_ref()),
            levels(l.blue.as_ref()),
            LevelsChannel::default(),
        ]),
        Psd::Curves(c) => Adjustment::Curves([
            curve(c.rgb.as_ref()),
            curve(c.red.as_ref()),
            curve(c.green.as_ref()),
            curve(c.blue.as_ref()),
            vec![(0, 0), (255, 255)],
        ]),
        Psd::Exposure(e) => Adjustment::Exposure {
            stops: e.exposure.unwrap_or(0.0) as f32,
            offset: e.offset.unwrap_or(0.0) as f32,
            gamma: e.gamma.filter(|g| *g > 0.0).unwrap_or(1.0) as f32,
        },
        Psd::Vibrance(v) => Adjustment::Vibrance {
            vibrance: int(v.vibrance),
            saturation: int(v.saturation),
        },
        Psd::HueSaturation(h) => hue_saturation(h),
        Psd::ColorBalance(b) => Adjustment::ColorBalance {
            shadows: balance(b.shadows.as_ref()),
            midtones: balance(b.midtones.as_ref()),
            highlights: balance(b.highlights.as_ref()),
            keep_luminosity: b.preserve_luminosity == Some(true),
        },
        Psd::BlackAndWhite(b) => black_white(b),
        Psd::GradientMap(g) => {
            gradient_map(g, record.and_then(|r| r.block(b"grdm")), layer, warnings)
        }
        Psd::Invert(_) => Adjustment::Invert,
        Psd::Threshold(t) => Adjustment::Threshold {
            level: byte(t.level.unwrap_or(128.0)),
        },
        Psd::Posterize(p) => Adjustment::Posterize {
            levels: byte(p.levels.unwrap_or(4.0)).max(2),
        },
        Psd::PhotoFilter(p) => photo_filter(p, record.and_then(|r| r.block(b"phfl"))),
        Psd::ChannelMixer(m) => channel_mixer(m),
        Psd::SelectiveColor(s) => selective_color(s),
        Psd::ColorLookup(c) => return color_lookup(c, layer, warnings),
    })
}
