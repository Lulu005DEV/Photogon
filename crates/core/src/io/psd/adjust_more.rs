//! The PSD adjustments that need more than a field-by-field copy.

use ag_psd::psd::*;

use super::gradient::{method_out, smoothness_out, stops_out};
use crate::adjust::hue_sat::Limits;
use crate::color::Rgba8;
use crate::fill::{ColorRamp, NoiseModel};

/// Flag stored in the master record's first field when colorizing.
pub const COLORIZE: f64 = 256.0;

pub fn hue_saturation(
    hue: i32,
    saturation: i32,
    lightness: i32,
    colorize: bool,
    shifts: Option<&[[i32; 3]; 6]>,
    limits: &[Limits; 6],
) -> HueSaturationAdjustment {
    let mut master = HueSaturationAdjustmentChannel {
        c: 25.0,
        ..HueSaturationAdjustmentChannel::default()
    };
    if colorize {
        // The master record starts with the colorize flag and its settings.
        master.a = COLORIZE;
        // From -179 to 180, as Photoshop has it.
        master.b = f64::from(180 - (180 - hue).rem_euclid(360));
        master.c = (50.0 + f64::from(saturation) / 2.0).clamp(0.0, 100.0);
        master.d = f64::from(lightness);
    } else {
        master.hue = f64::from(hue);
        master.saturation = f64::from(saturation);
        master.lightness = f64::from(lightness);
    }
    let range = |i: usize| {
        let [a, b, c, d] = limits[i].map(f64::from);
        let [hue, saturation, lightness] = shifts.map_or([0; 3], |s| s[i]).map(f64::from);
        Some(HueSaturationAdjustmentChannel {
            a,
            b,
            c,
            d,
            hue,
            saturation,
            lightness,
        })
    };
    HueSaturationAdjustment {
        master: Some(master),
        reds: range(0),
        yellows: range(1),
        greens: range(2),
        cyans: range(3),
        blues: range(4),
        magentas: range(5),
        ..HueSaturationAdjustment::default()
    }
}

/// With three sliders the secondaries are filled in from the primaries;
/// with six they are written as they are.
pub fn black_white(
    weights: [i32; 3],
    others: Option<[i32; 3]>,
    tint: Option<Rgba8>,
) -> BlackAndWhiteAdjustment {
    let [r, g, b] = weights.map(f64::from);
    let (y, c, m) = match others {
        Some([y, c, m]) => (f64::from(y), f64::from(c), f64::from(m)),
        None => (r + g, g + b, r + b),
    };
    let [tr, tg, tb, _] = tint.unwrap_or([225, 211, 179, 255]).map(f64::from);
    BlackAndWhiteAdjustment {
        reds: Some(r),
        yellows: Some(y),
        greens: Some(g),
        cyans: Some(c),
        blues: Some(b),
        magentas: Some(m),
        use_tint: Some(tint.is_some()),
        tint_color: Some(Color::Rgb(Rgb {
            r: tr,
            g: tg,
            b: tb,
        })),
        ..BlackAndWhiteAdjustment::default()
    }
}

pub fn gradient_map(ramp: &ColorRamp) -> GradientMapAdjustment {
    // The opacity of a map's colors is never used.
    let mut ramp = ramp.clone();
    ramp.clear.clear();
    ramp.stops.iter_mut().for_each(|s| s.color[3] = 255);
    let (colors, opacities) = stops_out(&ramp);
    let noise = ramp.noise;
    let four = |v: [f32; 4]| v.map(f64::from).to_vec();
    GradientMapAdjustment {
        name: Some("Custom".into()),
        gradient_type: match noise {
            Some(_) => GradientMapType::Noise,
            None => GradientMapType::Solid,
        },
        smoothness: Some(smoothness_out(&ramp)),
        color_stops: Some(colors),
        opacity_stops: Some(opacities),
        dither: Some(false),
        reverse: Some(false),
        method: Some(method_out(ramp.method)),
        roughness: noise.map(|n| f64::from(n.roughness) / 100.0),
        color_model: noise.map(|n| match n.model {
            NoiseModel::Rgb => GradientColorModel::Rgb,
            NoiseModel::Hsb => GradientColorModel::Hsb,
            NoiseModel::Lab => GradientColorModel::Lab,
        }),
        random_seed: noise.map(|n| f64::from(n.seed)),
        restrict_colors: noise.map(|n| n.restrict),
        add_transparency: noise.map(|n| n.transparency),
        min: noise.map(|n| four(n.min)),
        max: noise.map(|n| four(n.max)),
    }
}
