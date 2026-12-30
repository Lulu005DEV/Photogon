//! What there is in which color mode: adjustments, filters and blend modes
//! that Photoshop does not offer everywhere.
//!
//! Which adjustments work in CMYK was read off Photoshop's own pictures by the
//! psd-tools project (MIT); an adjustment layer that a mode does not have is
//! left out when the picture is drawn. The blend modes of Lab and 32 bits are
//! from Photoshop's manual, as is all that 32-bit pictures have.

use super::ColorMode;
use crate::adjust::Adjustment;
use crate::blend::BlendMode;
use crate::doc::Document;
use crate::filter::fx::FxKind;

impl ColorMode {
    /// CMYK, Lab or Multichannel: pixels that are not red, green and blue.
    fn is_other(&self) -> bool {
        matches!(self, Self::Cmyk | Self::Lab | Self::Multichannel)
    }

    /// Whether an adjustment does anything in this mode.
    pub fn has_adjustment(&self, a: &Adjustment) -> bool {
        use Adjustment as A;
        match a {
            A::Exposure { .. }
            | A::Vibrance { .. }
            | A::BlackWhite { .. }
            | A::ColorLookup(_)
            | A::MatchColor(_)
            | A::Light(_)
            | A::ColorVibrance(_)
            | A::ClarityDehaze(_)
            | A::Grain(_) => !self.is_other(),
            A::ChannelMixer { .. } | A::SelectiveColor { .. } => {
                !matches!(self, Self::Lab | Self::Multichannel)
            }
            A::HueSaturation { .. }
            | A::ColorBalance { .. }
            | A::PhotoFilter { .. }
            | A::ReplaceColor(_)
            | A::GradientMap { .. }
            | A::Desaturate => *self != Self::Multichannel,
            _ => true,
        }
    }

    /// Whether a filter from the table can be used in this mode.
    pub fn has_filter(&self, kind: FxKind) -> bool {
        use FxKind as K;
        let rgb_only = matches!(
            kind,
            K::CameraRaw
                | K::LensCorrection
                | K::OilPaint
                | K::LensFlare
                | K::LightingEffects
                | K::Flame
                | K::PictureFrame
                | K::Tree
                | K::HdrToning
                | K::HsbHsl
        );
        !self.is_restricted() && !(rgb_only && self.is_other())
    }

    /// Whether layers and brushes can use a blend mode. `light` is for
    /// pictures of linear light, at 32 bits.
    pub fn has_blend(&self, light: bool, mode: BlendMode) -> bool {
        use BlendMode as M;
        if light {
            return matches!(
                mode,
                M::PassThrough
                    | M::Normal
                    | M::Dissolve
                    | M::Darken
                    | M::Multiply
                    | M::DarkerColor
                    | M::Lighten
                    | M::LinearDodge
                    | M::LighterColor
                    | M::Difference
                    | M::Subtract
                    | M::Divide
                    | M::Hue
                    | M::Saturation
                    | M::Color
                    | M::Luminosity
            );
        }
        match self {
            Self::Lab => !matches!(
                mode,
                M::Darken
                    | M::ColorBurn
                    | M::Lighten
                    | M::ColorDodge
                    | M::Difference
                    | M::Exclusion
                    | M::Subtract
                    | M::Divide
            ),
            Self::Multichannel => !matches!(
                mode,
                M::Hue
                    | M::Saturation
                    | M::Color
                    | M::Luminosity
                    | M::DarkerColor
                    | M::LighterColor
            ),
            _ => true,
        }
    }
}

/// Whether a picture of linear light can get an adjustment. Layers with others
/// that it has already go on working.
fn light_adjustment(a: &Adjustment) -> bool {
    use Adjustment as A;
    matches!(
        a,
        A::Levels(_)
            | A::Exposure { .. }
            | A::Vibrance { .. }
            | A::HueSaturation { .. }
            | A::ChannelMixer { .. }
            | A::PhotoFilter { .. }
    )
}

fn light_filter(kind: FxKind) -> bool {
    use FxKind as K;
    matches!(
        kind,
        K::Average
            | K::RadialBlur
            | K::ShapeBlur
            | K::SurfaceBlur
            | K::Clouds
            | K::DifferenceClouds
            | K::LensFlare
            | K::SmartSharpen
            | K::Maximum
            | K::Minimum
            | K::Offset
            | K::HdrToning
    )
}

impl Document {
    /// Whether the picture can get an adjustment, by its mode and depth.
    pub fn offers_adjustment(&self, a: &Adjustment) -> bool {
        self.info.mode.has_adjustment(a) && (!self.is_light() || light_adjustment(a))
    }

    pub fn offers_filter(&self, kind: FxKind) -> bool {
        self.info.mode.has_filter(kind) && (!self.is_light() || light_filter(kind))
    }

    pub fn offers_blend(&self, mode: BlendMode) -> bool {
        self.info.mode.has_blend(self.is_light(), mode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_has_everything_and_the_others_do_not() {
        for m in BlendMode::ALL {
            assert!(ColorMode::Rgb.has_blend(false, m));
            assert!(ColorMode::Cmyk.has_blend(false, m));
        }
        assert!(!ColorMode::Lab.has_blend(false, BlendMode::ColorBurn));
        assert!(!ColorMode::Rgb.has_blend(true, BlendMode::Overlay));
        for &k in FxKind::ALL {
            assert!(ColorMode::Rgb.has_filter(k));
        }
        let mut deep = Document::new(4, 4, None);
        deep.set_depth(crate::Depth::Float);
        assert!(deep.offers_filter(FxKind::Clouds) && !deep.offers_filter(FxKind::Twirl));
        assert!(!ColorMode::Cmyk.has_filter(FxKind::OilPaint));
        assert!(ColorMode::Cmyk.has_filter(FxKind::Clouds));
        let vibrance = Adjustment::Vibrance {
            vibrance: 1,
            saturation: 0,
        };
        assert!(ColorMode::Rgb.has_adjustment(&vibrance));
        assert!(!ColorMode::Cmyk.has_adjustment(&vibrance));
        assert!(ColorMode::Lab.has_adjustment(&Adjustment::Invert));
    }
}
