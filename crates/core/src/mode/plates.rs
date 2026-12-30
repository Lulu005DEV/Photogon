//! The channels a colour mode is made of, shown one at a time as gray.
//! Alpha and spot channels live in `doc::channels`; these are the picture's
//! own channels. The ones of a Multichannel picture are its layers.

use super::ColorMode;
use crate::depth::Px;
use crate::rows::map;
use crate::tile::InkPx;
use crate::transfer::srgb_to_linear;

/// One channel of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plate {
    /// Red, green or blue (0, 1, 2).
    Rgb(u8),
    /// Cyan, magenta, yellow or black (0..=3).
    Ink(u8),
    /// Lightness, a or b (0, 1, 2).
    Lab(u8),
}

impl Plate {
    /// Where it is in a pixel with all its numbers.
    pub fn place(self) -> usize {
        match self {
            Self::Rgb(i) | Self::Lab(i) => usize::from(i.min(2)),
            Self::Ink(i) => [0, 1, 2, 4][usize::from(i.min(3))],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rgb(i) => ["Red", "Green", "Blue"][usize::from(i.min(2))],
            Self::Ink(i) => ["Cyan", "Magenta", "Yellow", "Black"][usize::from(i.min(3))],
            Self::Lab(i) => ["Lightness", "a", "b"][usize::from(i.min(2))],
        }
    }
}

/// The channels to list for a mode. Modes with one channel list none.
pub fn plates_for(mode: &ColorMode) -> Vec<Plate> {
    match mode {
        ColorMode::Rgb => (0..3).map(Plate::Rgb).collect(),
        ColorMode::Cmyk => (0..4).map(Plate::Ink).collect(),
        ColorMode::Lab => (0..3).map(Plate::Lab).collect(),
        _ => Vec::new(),
    }
}

/// What a plate looks like on screen, 0 to 1 per pixel: the channel as it is
/// stored. An ink is black where there is most of it, as printers' plates are,
/// and bare where the picture is see-through.
pub fn plate_values(plate: Plate, block: &[InkPx]) -> Vec<f32> {
    let at = plate.place();
    match plate {
        Plate::Ink(_) => map(block, |p| p[at] * p[3] + 1.0 - p[3]),
        _ => map(block, |p| p[at]),
    }
}

/// CIE L*a*b* (D50 white, as ICC profiles and Photoshop use) of an sRGB pixel.
pub fn lab_of(p: Px) -> [f32; 3] {
    let [r, g, b] = [0, 1, 2].map(|i| srgb_to_linear(p[i].clamp(0.0, 1.0)));
    // sRGB primaries adapted to D50 (Bradford).
    let x = 0.436_074_7 * r + 0.385_064_9 * g + 0.143_080_4 * b;
    let y = 0.222_504_5 * r + 0.716_878_6 * g + 0.060_616_9 * b;
    let z = 0.013_932_2 * r + 0.097_104_5 * g + 0.714_173_3 * b;
    let f = |t: f32| {
        if t > 216.0 / 24_389.0 {
            t.cbrt()
        } else {
            (24_389.0 / 27.0 * t + 16.0) / 116.0
        }
    };
    let (fx, fy, fz) = (f(x / 0.9642), f(y), f(z / 0.8249));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}
