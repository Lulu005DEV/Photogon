//! Converting pixels between profiles.

use std::sync::Arc;

use moxcms::{ColorProfile, Layout, RenderingIntent, TransformF32Executor, TransformOptions};
use rayon::prelude::*;

use super::profile::{Profile, ProfileError};
use crate::depth::Px;

/// How colours outside the destination's range are handled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    Perceptual,
    RelativeColorimetric,
    Saturation,
    AbsoluteColorimetric,
}

impl Intent {
    pub const ALL: [Self; 4] = [
        Self::Perceptual,
        Self::RelativeColorimetric,
        Self::Saturation,
        Self::AbsoluteColorimetric,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Perceptual => "Perceptual",
            Self::RelativeColorimetric => "Relative colorimetric",
            Self::Saturation => "Saturation",
            Self::AbsoluteColorimetric => "Absolute colorimetric",
        }
    }

    fn to_cms(self) -> RenderingIntent {
        match self {
            Self::Perceptual => RenderingIntent::Perceptual,
            Self::RelativeColorimetric => RenderingIntent::RelativeColorimetric,
            Self::Saturation => RenderingIntent::Saturation,
            Self::AbsoluteColorimetric => RenderingIntent::AbsoluteColorimetric,
        }
    }
}

/// A prepared conversion. Cheap to clone and safe to share between threads.
#[derive(Clone)]
pub struct Transform {
    exec: Arc<TransformF32Executor>,
}

fn options(intent: Intent, extended: bool) -> TransformOptions {
    TransformOptions {
        rendering_intent: intent.to_cms(),
        allow_extended_range_rgb_xyz: extended,
        ..TransformOptions::default()
    }
}

fn build(
    src: &ColorProfile,
    src_layout: Layout,
    dst: &ColorProfile,
    dst_layout: Layout,
    intent: Intent,
    extended: bool,
) -> Result<Transform, ProfileError> {
    let exec = src
        .create_transform_f32(src_layout, dst, dst_layout, options(intent, extended))
        .map_err(|e| ProfileError::Conversion(e.to_string()))?;
    Ok(Transform { exec })
}

fn rgb_form(profile: &Profile) -> Result<Arc<ColorProfile>, ProfileError> {
    profile.rgb_form().ok_or_else(|| {
        ProfileError::Conversion(format!(
            "\"{}\" is not an RGB or gray profile",
            profile.description()
        ))
    })
}

impl Transform {
    /// Between two profiles for pixels held as red, green, blue and alpha.
    /// Colours the destination cannot show are clipped to its range.
    pub fn rgb(src: &Profile, dst: &Profile, intent: Intent) -> Result<Self, ProfileError> {
        let (a, b) = (rgb_form(src)?, rgb_form(dst)?);
        build(&a, Layout::Rgba, &b, Layout::Rgba, intent, false)
    }

    /// Like `rgb`, but values below 0 or above 1 are carried through instead
    /// of clipped, for 32-bit documents. This works when the profiles' tone
    /// curves are formulas (sRGB, Display P3, gamma profiles); a profile whose
    /// curve is a table still clips.
    pub fn rgb_extended(
        src: &Profile,
        dst: &Profile,
        intent: Intent,
    ) -> Result<Self, ProfileError> {
        let (a, b) = (rgb_form(src)?, rgb_form(dst)?);
        build(&a, Layout::Rgba, &b, Layout::Rgba, intent, true)
    }

    /// RGB pixels (three channels per pixel) to the four inks of a CMYK profile.
    pub fn to_cmyk(rgb: &Profile, cmyk: &Profile, intent: Intent) -> Result<Self, ProfileError> {
        let rgb = rgb_form(rgb)?;
        build(&rgb, Layout::Rgb, &cmyk.parsed, Layout::Rgba, intent, false)
    }

    /// Four inks to RGB pixels (three channels per pixel).
    pub fn from_cmyk(cmyk: &Profile, rgb: &Profile, intent: Intent) -> Result<Self, ProfileError> {
        let rgb = rgb_form(rgb)?;
        build(&cmyk.parsed, Layout::Rgba, &rgb, Layout::Rgb, intent, false)
    }

    /// Converts the colour of straight-alpha pixels in place; alpha is kept.
    pub fn apply(&self, pixels: &mut [Px]) {
        pixels.par_chunks_mut(1 << 15).for_each(|chunk| {
            let source = chunk.as_flattened().to_vec();
            // The buffers match in length by construction, which is the only
            // way the conversion can fail, so the pixels are left alone then.
            let _ = self.exec.transform(&source, chunk.as_flattened_mut());
        });
    }

    /// Converts raw channel data (for the CMYK conversions).
    pub fn run(&self, source: &[f32], target: &mut [f32]) {
        let _ = self.exec.transform(source, target);
    }
}
