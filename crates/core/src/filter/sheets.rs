//! Filters on pictures that are not RGB: which of them treat every number of a
//! pixel alike, so that they can be run on the inks or on Lab as they are.

use super::Filter;
use super::fx::FxKind;
use crate::doc::{Document, LayerId};
use crate::mode::ColorMode;

impl Filter {
    /// Whether it works in `mode` on the picture's own values. The others are
    /// run on the picture as it looks in RGB, and turned back.
    fn is_even(self, doc: &Document) -> bool {
        use FxKind as K;
        let lab = doc.info.mode == ColorMode::Lab;
        if doc.is_light() && self.judges() {
            return false;
        }
        let Self::Fx(fx) = self else {
            // White does not mean paper in Lab's a and b.
            return !(lab && matches!(self, Self::FindEdges | Self::Vignette { .. }));
        };
        match fx.kind {
            K::Solarize => !lab,
            K::LensBlur
            | K::RadialBlur
            | K::SurfaceBlur
            | K::ShapeBlur
            | K::SmartBlur
            | K::SmartSharpen
            | K::DustScratches
            | K::Despeckle
            | K::Maximum
            | K::Minimum
            | K::Offset
            | K::Custom
            | K::Pinch
            | K::Spherize
            | K::Twirl
            | K::ZigZag
            | K::PolarCoordinates
            | K::Ripple
            | K::Wave
            | K::Shear
            | K::Displace
            | K::Crystallize
            | K::Facet
            | K::Fragment
            | K::Wind
            | K::Diffuse
            | K::FieldBlur
            | K::IrisBlur
            | K::TiltShiftBlur
            | K::SpinBlur
            | K::PathBlur
            | K::Average
            | K::Blur
            | K::BlurMore
            | K::SharpenEdges
            | K::SharpenMore => true,
            _ => false,
        }
    }

    /// Whether it looks at how far colors are apart or adds a gray, which
    /// mean something else in amounts of light.
    fn judges(self) -> bool {
        use FxKind as K;
        match self {
            Self::Fx(fx) => matches!(
                fx.kind,
                K::SurfaceBlur | K::SmartBlur | K::DustScratches | K::Despeckle | K::Solarize
            ),
            Self::FindEdges | Self::Vignette { .. } => true,
            Self::HighPass { .. } | Self::AddNoise { .. } | Self::Emboss { .. } => true,
            _ => false,
        }
    }

    /// Runs `work`, which filters layer `id`, the way that fits the mode.
    pub(super) fn in_mode(
        self,
        doc: &mut Document,
        id: LayerId,
        mut work: impl FnMut(&mut Document) -> bool,
    ) -> bool {
        if doc.is_rgb() || doc.info.sheet.is_some() {
            return work(doc);
        }
        if doc.info.mode == ColorMode::Multichannel || self.is_even(doc) {
            return doc.on_sheets(work);
        }
        doc.in_rgb(id, None, |doc, _| work(doc))
    }
}
