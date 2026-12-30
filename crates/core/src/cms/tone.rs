//! Gray scales: what a gray number means in light.

use moxcms::{ColorProfile, ToneReprCurve};
use serde::{Deserialize, Serialize};

use super::Profile;
use crate::transfer::srgb_to_linear;

/// The curve of a gray working space. 0 is black and 1 is white.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tone {
    /// The curve of sRGB.
    #[default]
    Srgb,
    /// A power, in hundredths.
    Gamma(u16),
    /// Black ink whose dots grow on paper: by so many percent of the area at
    /// half tone, and less towards both ends. (A file made in Photoshop shows
    /// that its 20% is a power, to within half a step of 255.)
    Gain(u8),
}

/// Points of the curve in a profile.
const POINTS: usize = 1024;

impl Tone {
    pub const ALL: [Self; 8] = [
        Self::Srgb,
        Self::Gamma(180),
        Self::Gamma(220),
        Self::Gain(10),
        Self::Gain(15),
        Self::Gain(20),
        Self::Gain(25),
        Self::Gain(30),
    ];

    pub fn label(self) -> String {
        match self {
            Self::Srgb => "sGray".into(),
            Self::Gamma(g) => format!("Gray Gamma {}.{}", g / 100, g % 100 / 10),
            Self::Gain(g) => format!("Dot Gain {g}%"),
        }
    }

    /// The amount of light a gray number stands for.
    pub fn light(self, v: f32) -> f32 {
        match self {
            Self::Srgb => srgb_to_linear(v),
            Self::Gamma(g) => v.max(0.0).powf(f32::from(g) / 100.0),
            // The power on which half tone is as dark as it grows to be.
            Self::Gain(g) => {
                let half = (0.5 - f32::from(g.min(49)) / 100.0).max(0.01);
                v.max(0.0).powf(half.ln() / 0.5f32.ln())
            }
        }
    }

    /// As a profile that can be stored in files.
    pub fn profile(self) -> Profile {
        let mut made = match self {
            Self::Srgb => return Profile::srgb(),
            Self::Gamma(g) => {
                let gamma = f32::from(g) / 100.0;
                return Profile::built(ColorProfile::new_gray_with_gamma(gamma), &self.label());
            }
            Self::Gain(_) => ColorProfile::new_gray_with_gamma(1.0),
        };
        let last = (POINTS - 1) as f32;
        let point = |i: usize| (self.light(i as f32 / last) * 65535.0 + 0.5) as u16;
        made.gray_trc = Some(ToneReprCurve::Lut((0..POINTS).map(point).collect()));
        Profile::built(made, &self.label())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::cms::{Intent, Space, Transform};
    use crate::transfer::linear_to_srgb;

    #[test]
    fn dots_grow_most_at_half_tone() {
        assert!((Tone::Gain(20).light(0.5) - 0.3).abs() < 1e-6);
        assert!((Tone::Gain(10).light(0.5) - 0.4).abs() < 1e-6);
        for t in [Tone::Gain(20), Tone::Gain(30)] {
            assert_eq!((t.light(0.0), t.light(1.0)), (0.0, 1.0));
            let grown = |v: f32| v - t.light(v);
            assert!(grown(0.5) > grown(0.1) && grown(0.5) > grown(0.9), "{t:?}");
        }
    }

    #[test]
    fn profiles_say_the_same_as_the_curves() {
        for tone in [Tone::Gamma(220), Tone::Gain(20)] {
            let made = tone.profile();
            assert_eq!(made.space(), Space::Gray);
            assert_eq!(made.description(), tone.label());
            let read = Profile::parse(made.bytes()).unwrap();
            let to = Transform::rgb(&read, &Profile::srgb(), Intent::RelativeColorimetric).unwrap();
            for v in [0.2f32, 0.5, 0.8] {
                let mut px = [[v, v, v, 1.0]];
                to.apply(&mut px);
                assert!(
                    (px[0][1] - linear_to_srgb(tone.light(v))).abs() < 0.01,
                    "{tone:?} {v}: {px:?}"
                );
            }
        }
    }
}
