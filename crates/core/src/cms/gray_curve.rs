//! What the numbers of a grayscale picture mean in light, by its profile.

use std::sync::{Arc, Mutex, PoisonError};

use super::link_curve::{Curve, part, word};
use super::working;

const STEPS: usize = 1024;

/// The curve of one gray profile, both ways.
#[derive(Debug, Clone, PartialEq)]
pub struct GrayCurve(Vec<f32>);

impl GrayCurve {
    fn of(light: impl Fn(f32) -> f32) -> Self {
        let mut top = 0.0f32;
        let point = |i| {
            // It only ever goes up, so that there is a way back.
            top = top.max(light(i as f32 / STEPS as f32));
            top
        };
        Self((0..=STEPS).map(point).collect())
    }

    /// The curve in a profile's own `kTRC`.
    fn read(profile: &[u8]) -> Option<Self> {
        let count = word(profile, 128)?.min(100);
        let entry = (0..count).map(|i| 132 + 12 * i);
        let entry = entry
            .into_iter()
            .find(|at| part(profile, *at, 4) == Some(b"kTRC"))?;
        let curve = Curve::one(profile, word(profile, entry + 4)?)?;
        let made = Self::of(|v| curve.at(v));
        (made.0[STEPS] > 0.0).then_some(made)
    }

    pub fn light(&self, v: f32) -> f32 {
        let place = v.clamp(0.0, 1.0) * STEPS as f32;
        let low = (place as usize).min(STEPS - 1);
        self.0[low] + (self.0[low + 1] - self.0[low]) * (place - low as f32)
    }

    /// The gray number for an amount of light.
    pub fn number(&self, light: f32) -> f32 {
        let i = self.0.partition_point(|l| *l < light);
        if i == 0 {
            return 0.0;
        }
        if i > STEPS {
            return 1.0;
        }
        let (a, b) = (self.0[i - 1], self.0[i]);
        ((i - 1) as f32 + (light - a) / (b - a).max(1e-12)) / STEPS as f32
    }
}

type Kept = Vec<(Arc<Vec<u8>>, Arc<GrayCurve>)>;

/// The curve of a picture with this profile, or of the working gray when it
/// has none. The last few are kept.
pub fn gray_curve(icc: Option<&Arc<Vec<u8>>>) -> Arc<GrayCurve> {
    static READY: Mutex<Kept> = Mutex::new(Vec::new());
    let assumed = || {
        let tone = working().gray;
        Arc::new(GrayCurve::of(|v| tone.light(v)))
    };
    let Some(icc) = icc else {
        return assumed();
    };
    let mut ready = READY.lock().unwrap_or_else(PoisonError::into_inner);
    let same = |b: &Arc<Vec<u8>>| Arc::ptr_eq(b, icc) || b == icc;
    if let Some((_, curve)) = ready.iter().find(|(b, _)| same(b)) {
        return curve.clone();
    }
    let made = GrayCurve::read(icc).map_or_else(assumed, Arc::new);
    ready.truncate(5);
    ready.insert(0, (icc.clone(), made.clone()));
    made
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cms::Tone;

    #[test]
    fn profiles_give_back_the_curve_they_were_made_with() {
        for tone in [Tone::Gamma(180), Tone::Gamma(220), Tone::Gain(20)] {
            let profile = tone.profile();
            let curve = gray_curve(Some(profile.bytes()));
            for v in [0.0, 0.1, 0.35, 0.5, 0.8, 1.0] {
                assert!(
                    (curve.light(v) - tone.light(v)).abs() < 2e-3,
                    "{tone:?} {v}"
                );
                assert!(
                    (curve.number(curve.light(v)) - v).abs() < 2e-3,
                    "{tone:?} {v}"
                );
            }
        }
    }
}
