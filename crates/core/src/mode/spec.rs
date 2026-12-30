//! A colour mode as it is written to the project file.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{ColorMode, Duotone, Ink, Palette};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ModeSpec {
    Rgb,
    Gray,
    Indexed { palette: Vec<[u8; 3]> },
    Bitmap,
    Duotone { inks: Vec<InkSpec> },
    Lab,
    Cmyk,
    Multichannel,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InkSpec {
    pub color: [u8; 3],
    pub curve: Vec<f32>,
}

impl From<&ColorMode> for ModeSpec {
    fn from(mode: &ColorMode) -> Self {
        match mode {
            ColorMode::Rgb => Self::Rgb,
            ColorMode::Gray => Self::Gray,
            ColorMode::Indexed(p) => Self::Indexed {
                palette: p.colors().to_vec(),
            },
            ColorMode::Bitmap => Self::Bitmap,
            ColorMode::Duotone(d) => Self::Duotone {
                inks: d
                    .inks
                    .iter()
                    .map(|i| InkSpec {
                        color: i.color,
                        curve: i.curve.to_vec(),
                    })
                    .collect(),
            },
            ColorMode::Lab => Self::Lab,
            ColorMode::Cmyk => Self::Cmyk,
            ColorMode::Multichannel => Self::Multichannel,
        }
    }
}

impl From<ModeSpec> for ColorMode {
    fn from(spec: ModeSpec) -> Self {
        match spec {
            ModeSpec::Rgb => Self::Rgb,
            ModeSpec::Gray => Self::Gray,
            ModeSpec::Indexed { palette } => Self::Indexed(Arc::new(Palette::new(palette))),
            ModeSpec::Bitmap => Self::Bitmap,
            ModeSpec::Duotone { inks } => Self::Duotone(Duotone {
                inks: inks.into_iter().take(4).map(ink).collect(),
            }),
            ModeSpec::Lab => Self::Lab,
            ModeSpec::Cmyk => Self::Cmyk,
            ModeSpec::Multichannel => Self::Multichannel,
        }
    }
}

/// A curve with the wrong number of points is stretched to the right count
/// by repeating its last value.
fn ink(spec: InkSpec) -> Ink {
    let mut ink = Ink::linear(spec.color);
    for (slot, v) in ink.curve.iter_mut().zip(spec.curve) {
        *slot = v.clamp(0.0, 1.0);
    }
    ink
}
