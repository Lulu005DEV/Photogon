//! Color Range: a mask from how close each pixel is to chosen colours, or to
//! a hue or tonal band, softened by a fuzziness amount.

use super::image::Image;
use crate::mode::lab_of;

#[derive(Clone, Debug, PartialEq)]
pub enum Range {
    /// Colours picked with the eyedropper, matched in L*a*b*.
    Sampled(Vec<[f32; 3]>),
    /// A hue band: 0 reds, 1 yellows, 2 greens, 3 cyans, 4 blues, 5 magentas.
    Hue(u8),
    Shadows,
    Midtones,
    Highlights,
}

impl Range {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Sampled(_) => "Sampled colors",
            Self::Hue(0) => "Reds",
            Self::Hue(1) => "Yellows",
            Self::Hue(2) => "Greens",
            Self::Hue(3) => "Cyans",
            Self::Hue(4) => "Blues",
            Self::Hue(_) => "Magentas",
            Self::Shadows => "Shadows",
            Self::Midtones => "Midtones",
            Self::Highlights => "Highlights",
        }
    }
}

fn lab(p: [f32; 3]) -> [f32; 3] {
    lab_of([p[0], p[1], p[2], 1.0])
}

/// Hue in degrees, saturation and value of an RGB colour.
fn hsv(p: [f32; 3]) -> (f32, f32, f32) {
    let (hi, lo) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
    let d = hi - lo;
    let hue = if d <= 1e-6 {
        0.0
    } else if hi == p[0] {
        60.0 * ((p[1] - p[2]) / d).rem_euclid(6.0)
    } else if hi == p[1] {
        60.0 * ((p[2] - p[0]) / d + 2.0)
    } else {
        60.0 * ((p[0] - p[1]) / d + 4.0)
    };
    (hue, if hi <= 1e-6 { 0.0 } else { d / hi }, hi)
}

fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Coverage 0..=255 for every pixel. `fuzziness` is 0..=1: 0 takes only
/// colours that match closely, 1 takes everything fairly near.
pub fn colour_range(image: &Image, range: &Range, fuzziness: f32) -> Vec<u8> {
    let fuzz = fuzziness.clamp(0.0, 1.0);
    let samples: Vec<[f32; 3]> = match range {
        Range::Sampled(colours) => colours.iter().map(|&c| lab(c)).collect(),
        _ => Vec::new(),
    };
    let reach = 4.0 + fuzz * 90.0;
    image
        .px
        .iter()
        .map(|&p| {
            let cover = match range {
                Range::Sampled(_) => {
                    let l = lab(p);
                    let nearest = samples
                        .iter()
                        .map(|s| {
                            ((l[0] - s[0]).powi(2) + (l[1] - s[1]).powi(2) + (l[2] - s[2]).powi(2))
                                .sqrt()
                        })
                        .fold(f32::MAX, f32::min);
                    soft((reach - nearest) / (reach * 0.6))
                }
                Range::Hue(band) => {
                    let (hue, sat, val) = hsv(p);
                    let away = (hue - f32::from(*band) * 60.0 + 180.0).rem_euclid(360.0) - 180.0;
                    let width = 20.0 + fuzz * 40.0;
                    soft((width - away.abs()) / (width * 0.6)) * soft(sat * 5.0) * soft(val * 8.0)
                }
                tone => {
                    let luma = 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2];
                    let (lo, hi) = match tone {
                        Range::Shadows => (-1.0, 0.33),
                        Range::Midtones => (0.33, 0.67),
                        _ => (0.67, 2.0),
                    };
                    let away = (lo - luma).max(luma - hi).max(0.0);
                    soft(1.0 - away / (0.02 + fuzz * 0.3))
                }
            };
            (cover * 255.0 + 0.5) as u8
        })
        .collect()
}
