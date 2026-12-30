//! The sliders that the whole picture and every mask have in common.

use serde::{Deserialize, Serialize};

/// Which section of the panel a slider stands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Light,
    Color,
    Effects,
    Detail,
}

pub struct Knob {
    pub name: &'static str,
    /// Adobe's published name in an XMP file: for the picture, and for a mask.
    pub xmp: &'static str,
    pub local: &'static str,
    pub low: f32,
    pub high: f32,
    pub part: Part,
    /// Whether the whole picture has it, and whether a mask has it.
    pub on: (bool, bool),
}

const fn knob(name: &'static str, xmp: &'static str, local: &'static str, part: Part) -> Knob {
    Knob {
        name,
        xmp,
        local,
        low: -100.0,
        high: 100.0,
        part,
        on: (true, true),
    }
}

const fn only(k: Knob, on: (bool, bool)) -> Knob {
    Knob { on, ..k }
}

pub const EXPOSURE: usize = 0;
pub const CONTRAST: usize = 1;
pub const HIGHLIGHTS: usize = 2;
pub const SHADOWS: usize = 3;
pub const WHITES: usize = 4;
pub const BLACKS: usize = 5;
pub const TEMPERATURE: usize = 6;
pub const TINT: usize = 7;
pub const HUE: usize = 8;
pub const VIBRANCE: usize = 9;
pub const SATURATION: usize = 10;
pub const TEXTURE: usize = 11;
pub const CLARITY: usize = 12;
pub const DEHAZE: usize = 13;
pub const SHARPNESS: usize = 14;
pub const NOISE: usize = 15;
pub const COUNT: usize = 16;

pub static KNOBS: [Knob; COUNT] = [
    Knob {
        low: -5.0,
        high: 5.0,
        ..knob("Exposure", "Exposure2012", "LocalExposure2012", Part::Light)
    },
    knob("Contrast", "Contrast2012", "LocalContrast2012", Part::Light),
    knob(
        "Highlights",
        "Highlights2012",
        "LocalHighlights2012",
        Part::Light,
    ),
    knob("Shadows", "Shadows2012", "LocalShadows2012", Part::Light),
    knob("Whites", "Whites2012", "LocalWhites2012", Part::Light),
    knob("Blacks", "Blacks2012", "LocalBlacks2012", Part::Light),
    knob(
        "Temperature",
        "IncrementalTemperature",
        "LocalTemperature",
        Part::Color,
    ),
    knob("Tint", "IncrementalTint", "LocalTint", Part::Color),
    only(knob("Hue", "", "LocalHue", Part::Color), (false, true)),
    only(knob("Vibrance", "Vibrance", "", Part::Color), (true, false)),
    knob("Saturation", "Saturation", "LocalSaturation", Part::Color),
    knob("Texture", "Texture", "LocalTexture", Part::Effects),
    knob("Clarity", "Clarity2012", "LocalClarity2012", Part::Effects),
    knob("Dehaze", "Dehaze", "LocalDehaze", Part::Effects),
    only(
        knob("Sharpness", "", "LocalSharpness", Part::Detail),
        (false, true),
    ),
    only(
        knob("Noise", "", "LocalLuminanceNoise", Part::Detail),
        (false, true),
    ),
];

/// A value for each of `KNOBS`. In a file only those that are not 0 stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "Vec<(u8, f32)>", into = "Vec<(u8, f32)>")]
pub struct Knobs(pub [f32; COUNT]);

impl From<Vec<(u8, f32)>> for Knobs {
    fn from(list: Vec<(u8, f32)>) -> Self {
        let mut out = Self::default();
        for (i, v) in list {
            if let Some(slot) = out.0.get_mut(usize::from(i)).filter(|_| v.is_finite()) {
                *slot = v;
            }
        }
        out
    }
}

impl From<Knobs> for Vec<(u8, f32)> {
    fn from(k: Knobs) -> Self {
        let all = k.0.into_iter().enumerate();
        all.filter(|(_, v)| *v != 0.0)
            .map(|(i, v)| (i as u8, v))
            .collect()
    }
}

impl Knobs {
    pub fn is_zero(&self) -> bool {
        self.0.iter().all(|v| *v == 0.0)
    }

    /// Adds another set, `by` as strong. The sum stays within one and a half
    /// times what one slider gives.
    pub fn add(&mut self, other: &Self, by: f32) {
        for (i, (v, o)) in self.0.iter_mut().zip(&other.0).enumerate() {
            let k = &KNOBS[i];
            *v = (*v + o * by).clamp(k.low * 1.5, k.high * 1.5);
        }
    }
}
