//! Gradients to and from PSD: colour stops, opacity stops, middles,
//! Smoothness and Method.

use ag_psd::psd::{
    Color, ColorStop, EffectGradient, GradientColorModel, GradientMapAdjustment,
    InterpolationMethod, OpacityStop, Rgb,
};

use super::fx::Notes;
use crate::fill::{Clear, ColorRamp, Method, Noise, NoiseModel, Stop};

/// A gradient that names no method is from before Photoshop had them, and
/// is drawn the plain way.
pub fn method_in(m: Option<InterpolationMethod>) -> Option<Method> {
    m.map(|m| match m {
        InterpolationMethod::Classic => Method::Classic,
        InterpolationMethod::Perceptual => Method::Perceptual,
        InterpolationMethod::Linear => Method::Linear,
        InterpolationMethod::Smooth => Method::Smooth,
    })
}

/// The method a setting names by its four letters.
pub fn method_named(name: &str) -> Option<InterpolationMethod> {
    Some(match name {
        "Gcls" => InterpolationMethod::Classic,
        "Perc" => InterpolationMethod::Perceptual,
        "Lnr " => InterpolationMethod::Linear,
        "Smoo" => InterpolationMethod::Smooth,
        _ => return None,
    })
}

pub fn method_out(m: Method) -> InterpolationMethod {
    match m {
        Method::Classic => InterpolationMethod::Classic,
        Method::Perceptual => InterpolationMethod::Perceptual,
        Method::Linear => InterpolationMethod::Linear,
        Method::Smooth => InterpolationMethod::Smooth,
    }
}

/// The ramp of these stops; `smoothness` is 0 to 1.
pub fn ramp_of(
    n: &mut Notes,
    colors: &[ColorStop],
    opacities: &[OpacityStop],
    smoothness: Option<f64>,
    method: Option<InterpolationMethod>,
) -> ColorRamp {
    // The file keeps a middle with the stop after it, Photogon with the one
    // before.
    let after = |mids: &[f64], i: usize| mids.get(i + 1).map_or(0.5, |m| *m as f32);
    let mids: Vec<f64> = colors.iter().map(|s| s.midpoint).collect();
    let stops = colors.iter().enumerate().map(|(i, s)| {
        let mut stop = Stop::new(s.location as f32, n.color(Some(&s.color)));
        stop.mid = after(&mids, i);
        stop
    });
    let mut ramp = ColorRamp::of(stops.collect());
    if let [only] = ramp.stops[..] {
        ramp.stops.push(Stop { pos: 1.0, ..only });
    }
    if opacities.iter().any(|s| s.opacity < 0.999) {
        let mids: Vec<f64> = opacities.iter().map(|s| s.midpoint).collect();
        ramp.clear = opacities
            .iter()
            .enumerate()
            .map(|(i, s)| Clear {
                pos: s.location as f32,
                opacity: s.opacity.clamp(0.0, 1.0) as f32,
                mid: after(&mids, i),
            })
            .collect();
    }
    ramp.method = method_in(method).unwrap_or_default();
    // A tenth of a percent is as fine as anyone sets it; what is written for
    // none at all comes back as none.
    let percent = (smoothness.unwrap_or(1.0) * 1000.0).round() / 10.0;
    ramp.smooth = percent.clamp(0.0, 100.0) as f32;
    ramp.tidy();
    ramp
}

/// `ag-psd` 0.3.0 divides the places of stops by the smoothness as well as by
/// their full scale. This takes that back.
pub fn true_places<S>(
    stops: &mut [S],
    smoothness: Option<f64>,
    place: impl Fn(&mut S) -> &mut f64,
) {
    let last = stops.len().saturating_sub(1).max(1) as f64;
    for (i, stop) in stops.iter_mut().enumerate() {
        let at = place(stop);
        // With no smoothness at all, some of its readers divide by the full
        // scale alone, and the others by nothing.
        *at *= smoothness.filter(|s| *s > 0.0).unwrap_or(1.0);
        if !at.is_finite() {
            // Nothing is left of a place divided by zero.
            *at = i as f64 / last;
        }
    }
}

/// What a noise gradient of the file is rolled with.
pub struct Rolled<'a> {
    pub seed: Option<f64>,
    /// 0 to 1.
    pub roughness: Option<f64>,
    pub model: Option<GradientColorModel>,
    pub restrict: Option<bool>,
    pub transparency: Option<bool>,
    pub min: &'a [f64],
    pub max: &'a [f64],
}

impl Rolled<'_> {
    pub fn ramp(&self, n: &mut Notes) -> ColorRamp {
        n.add("The bands of a noise gradient lie elsewhere than in Photoshop");
        let limits = |v: &[f64], none: f32| {
            let at = |k: usize| v.get(k).map_or(none, |v| v.clamp(0.0, 1.0) as f32);
            [at(0), at(1), at(2), at(3)]
        };
        ColorRamp::rolled(Noise {
            seed: self.seed.unwrap_or(1.0) as i64 as u32,
            roughness: (self.roughness.unwrap_or(0.5) * 100.0).clamp(0.0, 100.0) as f32,
            model: match self.model {
                Some(GradientColorModel::Hsb | GradientColorModel::Hsl) => NoiseModel::Hsb,
                Some(GradientColorModel::Lab) => NoiseModel::Lab,
                _ => NoiseModel::Rgb,
            },
            min: limits(self.min, 0.0),
            max: limits(self.max, 1.0),
            restrict: self.restrict.unwrap_or(false),
            transparency: self.transparency.unwrap_or(false),
        })
    }
}

/// The noise gradient of a Gradient Map.
pub fn map_noise(n: &mut Notes, g: &GradientMapAdjustment) -> ColorRamp {
    let rolled = Rolled {
        seed: g.random_seed,
        roughness: g.roughness,
        model: g.color_model,
        restrict: g.restrict_colors,
        transparency: g.add_transparency,
        min: g.min.as_deref().unwrap_or(&[]),
        max: g.max.as_deref().unwrap_or(&[]),
    };
    rolled.ramp(n)
}

/// A PSD gradient as a ramp.
pub fn ramp_in(
    n: &mut Notes,
    g: Option<&EffectGradient>,
    method: Option<InterpolationMethod>,
) -> ColorRamp {
    let g = match g {
        Some(EffectGradient::Solid(g)) => g,
        Some(EffectGradient::Noise(g)) => {
            let rolled = Rolled {
                seed: g.random_seed,
                roughness: g.roughness,
                model: g.color_model,
                restrict: g.restrict_colors,
                transparency: g.add_transparency,
                min: &g.min,
                max: &g.max,
            };
            return rolled.ramp(n);
        }
        None => return ColorRamp::grey(),
    };
    let (mut colors, mut clear) = (g.color_stops.clone(), g.opacity_stops.clone());
    true_places(&mut colors, g.smoothness, |s| &mut s.location);
    true_places(&mut clear, g.smoothness, |s| &mut s.location);
    ramp_of(n, &colors, &clear, g.smoothness, method)
}

/// The smoothness to write, 0 to 1. Never quite nothing, because `ag-psd`
/// multiplies the places of the stops by it; see `true_places`.
pub fn smoothness_out(ramp: &ColorRamp) -> f64 {
    (f64::from(ramp.smooth) / 100.0 * 4096.0).round().max(1.0) / 4096.0
}

pub fn stops_out(ramp: &ColorRamp) -> (Vec<ColorStop>, Vec<OpacityStop>) {
    let share = smoothness_out(ramp);
    let before = |mids: &[f32], i: usize| {
        let own = i.checked_sub(1).and_then(|i| mids.get(i));
        own.map_or(0.5, |m| f64::from(*m))
    };
    let mids: Vec<f32> = ramp.stops.iter().map(|s| s.mid).collect();
    let colors = ramp.stops.iter().enumerate().map(|(i, s)| ColorStop {
        color: Color::Rgb(Rgb {
            r: f64::from(s.color[0]),
            g: f64::from(s.color[1]),
            b: f64::from(s.color[2]),
        }),
        location: f64::from(s.pos) / share,
        midpoint: before(&mids, i),
    });
    let clear = ramp.opacity_stops();
    let mids: Vec<f32> = clear.iter().map(|c| c.mid).collect();
    let opacities = clear.iter().enumerate().map(|(i, c)| OpacityStop {
        opacity: f64::from(c.opacity),
        location: f64::from(c.pos) / share,
        midpoint: before(&mids, i),
    });
    (colors.collect(), opacities.collect())
}
