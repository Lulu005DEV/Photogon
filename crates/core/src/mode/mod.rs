//! Colour modes. The mode says what the numbers of a pixel mean (see `space`)
//! and keeps gray and indexed pictures inside their range when they are shown
//! or written out (`finish`). Converting between modes rewrites the
//! stored pixels, and every conversion is one undo step.

mod between;
mod channels;
mod convert;
pub(crate) mod dither;
mod duotone;
mod light;
mod offers;
mod palette;
mod plates;
mod spec;

use std::sync::Arc;

pub use convert::{ModeError, ModeRequest};
pub use dither::BitmapMethod;
pub use duotone::{CURVE_POINTS, Duotone, Ink};
pub use palette::{Palette, PaletteKind};
pub use plates::{Plate, lab_of, plate_values, plates_for};
pub use spec::ModeSpec;

use crate::color::{Rgba8, from_f32, luma, to_f32};
use crate::depth::Px;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum ColorMode {
    #[default]
    Rgb,
    Gray,
    /// A table of up to 256 colours; the pixels are kept to it.
    Indexed(Arc<Palette>),
    /// Black and white only.
    Bitmap,
    /// Gray, printed with one to four inks.
    Duotone(Duotone),
    /// Lightness, a and b.
    Lab,
    /// Cyan, magenta, yellow and black, as light.
    Cmyk,
    /// Raster layers that are one channel each; see `composite::sheets`.
    Multichannel,
}

impl ColorMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Rgb => "RGB Color",
            Self::Gray => "Grayscale",
            Self::Indexed(_) => "Indexed Color",
            Self::Bitmap => "Bitmap",
            Self::Duotone(_) => "Duotone",
            Self::Lab => "Lab Color",
            Self::Cmyk => "CMYK Color",
            Self::Multichannel => "Multichannel",
        }
    }

    /// A short name for the status bar and file information.
    pub fn short(&self) -> &'static str {
        match self {
            Self::Rgb => "RGB",
            Self::Gray => "Gray",
            Self::Indexed(_) => "Indexed",
            Self::Bitmap => "Bitmap",
            Self::Duotone(_) => "Duotone",
            Self::Lab => "Lab",
            Self::Cmyk => "CMYK",
            Self::Multichannel => "Multichannel",
        }
    }

    /// What Levels, Curves and Blend If call all channels together, and then
    /// each of them.
    pub fn channel_names(&self) -> &'static [&'static str] {
        match self {
            Self::Rgb | Self::Indexed(_) => &["RGB", "Red", "Green", "Blue"],
            Self::Cmyk => &["CMYK", "Cyan", "Magenta", "Yellow", "Black"],
            Self::Lab => &["Lab", "Lightness", "a", "b"],
            Self::Gray | Self::Bitmap | Self::Duotone(_) | Self::Multichannel => &["Gray"],
        }
    }

    /// Whether this is the same kind of mode (settings aside).
    pub fn same_kind(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }

    /// One brightness value stands for the colour: the colour panel shows a
    /// single slider.
    pub fn is_single_channel(&self) -> bool {
        matches!(self, Self::Gray | Self::Bitmap | Self::Duotone(_))
    }

    /// The pixels hold colours only from a fixed set, so colour adjustments
    /// and filters have nothing sensible to do.
    pub fn is_restricted(&self) -> bool {
        matches!(self, Self::Indexed(_) | Self::Bitmap)
    }

    /// Keeps pixels inside the mode's range, for the screen and for export.
    /// Stored layers are not changed; they are brought into range when the
    /// image is converted.
    pub fn finish(&self, block: &mut [Px]) {
        match self {
            Self::Rgb | Self::Lab | Self::Cmyk | Self::Multichannel => {}
            Self::Gray => to_gray(block),
            Self::Bitmap => {
                for p in block {
                    let v = f32::from(luma(p[0], p[1], p[2]) >= 0.5);
                    p[..3].copy_from_slice(&[v; 3]);
                }
            }
            Self::Indexed(palette) => palette.snap(block),
            Self::Duotone(duotone) => duotone.apply(block),
        }
    }

    /// A painting colour made valid for this mode.
    pub fn conform(&self, color: Rgba8) -> Rgba8 {
        let mut one = [to_f32(color)];
        match self {
            Self::Duotone(_) | Self::Multichannel => to_gray(&mut one),
            other => other.finish(&mut one),
        }
        let mut out = from_f32(one[0]);
        out[3] = color[3];
        out
    }
}

fn to_gray(block: &mut [Px]) {
    for p in block {
        let v = luma(p[0], p[1], p[2]);
        p[..3].copy_from_slice(&[v; 3]);
    }
}
