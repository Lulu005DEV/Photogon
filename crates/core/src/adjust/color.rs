//! Adjustments that need all three channels together, or that must not clamp
//! (so HDR values above 1.0 survive). Colours are 0..1 floats.

use std::sync::Arc;

use super::balance::balance;
use super::vibrance::vibrance;
use super::{Adjustment, hue_sat};
use crate::cms::GrayCurve;
use crate::fill::ColorRamp;

pub type Function = Box<dyn Fn([f32; 3]) -> [f32; 3] + Send + Sync>;

pub(super) fn luma(p: [f32; 3]) -> f32 {
    crate::color::luma(p[0], p[1], p[2])
}

pub(super) fn function(adjustment: &Adjustment) -> Function {
    let unit = |v: i32| (v as f32 / 100.0).clamp(-1.0, 1.0);
    match *adjustment {
        Adjustment::HueSaturation {
            hue,
            saturation,
            lightness,
            colorize,
            ref ranges,
            ref limits,
        } => {
            let [h, s, l] = [hue as f32, unit(saturation), unit(lightness)];
            if colorize {
                hue_sat::colorize(h, s, l)
            } else {
                let ranges = hue_sat::Ranges::new(ranges.as_deref(), limits.as_deref());
                hue_sat::function([h, s, l], ranges)
            }
        }
        Adjustment::ColorBalance {
            shadows,
            midtones,
            highlights,
            keep_luminosity,
        } => balance([shadows, midtones, highlights], keep_luminosity),
        Adjustment::Light(l) => {
            let tones = l.tones();
            Box::new(move |c| l.map(c, &tones))
        }
        Adjustment::ColorVibrance(v) => {
            let more = vibrance(unit(v.vibrance), unit(v.saturation));
            Box::new(move |c| more(v.map(c)))
        }
        Adjustment::Vibrance {
            vibrance: amount,
            saturation,
        } => vibrance(unit(amount), unit(saturation)),
        Adjustment::BlackWhite {
            weights: [r, g, b],
            others: Some([y, c, m]),
            tint,
        } => {
            let grey = super::ranges::black_white([r, y, g, c, b, m]);
            match tint {
                Some(t) => super::ranges::tinted(grey, t),
                None => grey,
            }
        }
        Adjustment::BlackWhite { weights, tint, .. } => {
            let grey: Function = Box::new(move |p| {
                let sum: f32 = (0..3).map(|i| p[i] * weights[i] as f32).sum();
                [sum / 100.0; 3]
            });
            match tint {
                Some(t) => super::ranges::tinted(grey, t),
                None => grey,
            }
        }
        Adjustment::PhotoFilter {
            colour,
            density,
            keep_luminosity,
        } => super::mixers::photo(colour, density, keep_luminosity),
        Adjustment::ChannelMixer { mono, rows, .. } => super::mixers::mixer(mono, rows),
        Adjustment::SelectiveColor { relative, shifts } => {
            super::mixers::selective(relative, shifts)
        }
        Adjustment::ColorLookup(ref lookup) => match lookup.table() {
            Some(table) => Box::new(move |p| table.sample(p)),
            None => Box::new(|p| p),
        },
        Adjustment::Equalize { ref table } => super::auto::equalizer(table.clone()),
        Adjustment::ReplaceColor(replace) => super::replace::function(replace),
        Adjustment::MatchColor(matched) => super::matching::function(matched),
        Adjustment::GradientMap {
            dark,
            light,
            ref ramp,
        } => {
            let mut ramp = ramp.clone().unwrap_or_else(|| ColorRamp::two(dark, light));
            // A map recolours; it has no transparency of its own.
            ramp.stops.iter_mut().for_each(|s| s.color[3] = 255);
            Box::new(move |p| {
                let c = ramp.at(luma(p));
                [c[0], c[1], c[2]]
            })
        }
        Adjustment::Threshold { level } => {
            let level = f32::from(level) / 255.0;
            Box::new(move |p| [if luma(p) >= level { 1.0 } else { 0.0 }; 3])
        }
        // The same as Saturation at -100: halfway between the brightest and
        // the darkest channel.
        Adjustment::Desaturate => Box::new(|p| {
            let (max, min) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
            [(max + min) / 2.0; 3]
        }),
        Adjustment::Invert => Box::new(|p| p.map(|v| 1.0 - v)),
        Adjustment::Posterize { levels } => {
            let n = f32::from(levels.max(2));
            Box::new(move |p| p.map(|v| (v * n).floor().clamp(0.0, n - 1.0) / (n - 1.0)))
        }
        Adjustment::Exposure {
            stops,
            offset,
            gamma,
        } => {
            let scale = 2f32.powf(stops);
            let gamma = gamma.clamp(0.1, 10.0);
            // Exposure works on linear light, and does not clamp: in a 32-bit
            // picture it can push values above 1.0.
            Box::new(move |p| {
                p.map(|v| {
                    let linear = (v.max(0.0).powf(2.2) * scale + offset).max(0.0);
                    linear.powf(1.0 / 2.2).powf(1.0 / gamma)
                })
            })
        }
        // Table-based adjustments never reach here.
        _ => Box::new(|p| p),
    }
}

/// Exposure in a grayscale picture, whose profile says what its numbers mean
/// in light. `None` for all other adjustments.
pub(super) fn gray_exposure(adjustment: &Adjustment, curve: &Arc<GrayCurve>) -> Option<Function> {
    let Adjustment::Exposure {
        stops,
        offset,
        gamma,
    } = *adjustment
    else {
        return None;
    };
    let (scale, gamma) = (2f32.powf(stops), gamma.clamp(0.1, 10.0));
    let curve = Arc::clone(curve);
    Some(Box::new(move |p| {
        let light = (curve.light(p[0]) * scale + offset).max(0.0);
        [curve.number(light).powf(1.0 / gamma); 3]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposure_can_push_values_above_one() {
        let f = function(&Adjustment::Exposure {
            stops: 2.0,
            offset: 0.0,
            gamma: 1.0,
        });
        assert!(f([0.8, 0.8, 0.8])[0] > 1.5);
        assert_eq!(f([0.0; 3]), [0.0; 3]);
    }

    #[test]
    fn invert_and_desaturate_keep_precision() {
        let invert = function(&Adjustment::Invert);
        assert_eq!(invert([0.25, 0.5, 1.0]), [0.75, 0.5, 0.0]);
        let grey = function(&Adjustment::Desaturate)([1.0, 0.0, 0.0]);
        assert!((grey[0] - 0.5).abs() < 1e-6 && grey[0] == grey[2]);
    }
}
