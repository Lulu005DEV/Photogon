//! Image Size: every layer resampled to a new size, by the method chosen.

use kurbo::Affine;

use super::image::transform_all;
use super::kernel::Kernel;
use super::resample::Quality;
use crate::doc::{Document, LayerId, LayerKind, MAX_EDGE};
use crate::filter::{self, Filter};
use crate::text::FontLibrary;

/// The list in Image Size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Method {
    /// Preserve Details to enlarge, Bicubic Sharper to reduce.
    #[default]
    Automatic,
    /// Basic: bicubic, then edges are sharpened.
    PreserveDetails,
    BicubicSmoother,
    BicubicSharper,
    Bicubic,
    Bilinear,
    Nearest,
}

impl Method {
    pub const ALL: [(Self, &'static str); 7] = [
        (Self::Automatic, "Automatic"),
        (
            Self::PreserveDetails,
            "Preserve Details (basic) (enlargement)",
        ),
        (Self::BicubicSmoother, "Bicubic Smoother (enlargement)"),
        (Self::BicubicSharper, "Bicubic Sharper (reduction)"),
        (Self::Bicubic, "Bicubic (smooth gradients)"),
        (Self::Bilinear, "Bilinear"),
        (Self::Nearest, "Nearest Neighbor (hard edges)"),
    ];

    pub fn label(self) -> &'static str {
        Self::ALL.iter().find(|m| m.0 == self).map_or("", |m| m.1)
    }

    /// What Automatic stands for when the picture grows by `factor`.
    pub fn settle(self, factor: f64) -> Self {
        match self {
            Self::Automatic if factor > 1.0 => Self::PreserveDetails,
            Self::Automatic => Self::BicubicSharper,
            other => other,
        }
    }

    pub fn quality(self, factor: f64) -> Quality {
        Quality::Scale(match self.settle(factor) {
            Self::Nearest => return Quality::Nearest,
            Self::Bilinear => Kernel::Bilinear,
            Self::BicubicSmoother => Kernel::Smoother,
            Self::BicubicSharper => Kernel::Sharper,
            _ => Kernel::Bicubic,
        })
    }
}

/// How much edges are sharpened after Preserve Details, and how widely.
pub fn detail_mask(factor: f64) -> Filter {
    Filter::UnsharpMask {
        radius: (0.45 * factor).clamp(0.5, 6.0) as f32,
        amount: 0.6,
        threshold: 0,
    }
}

fn sharpen(doc: &mut Document, factor: f64) {
    let ids: Vec<LayerId> = doc
        .layers()
        .filter(|l| matches!(l.props.kind, LayerKind::Raster) && !l.props.locks.pixels)
        .map(|l| l.id)
        .collect();
    // The selection must not hold the sharpening back.
    let selection = doc.selection.take();
    for id in ids {
        filter::apply_to_layer(doc, id, detail_mask(factor));
    }
    doc.selection = selection;
}

/// Resamples the picture to `width` by `height`. With `styles` the sizes in
/// layer styles and pattern fills grow or shrink with it.
pub fn scale_image(
    doc: &mut Document,
    (width, height): (u32, u32),
    method: Method,
    styles: bool,
    fonts: &mut FontLibrary,
) -> bool {
    let valid = 1..=MAX_EDGE;
    let same = (width, height) == (doc.width, doc.height);
    if !valid.contains(&width) || !valid.contains(&height) || same {
        return false;
    }
    let (sx, sy) = (
        f64::from(width) / f64::from(doc.width),
        f64::from(height) / f64::from(doc.height),
    );
    let factor = (sx * sy).sqrt();
    let map = Affine::scale_non_uniform(sx, sy);
    transform_all(doc, map, method.quality(factor), fonts);
    (doc.width, doc.height) = (width, height);
    doc.extras.marks.clip(doc.canvas());
    if method.settle(factor) == Method::PreserveDetails && factor > 1.0 {
        sharpen(doc, factor);
    }
    if styles {
        doc.scale_styles(factor as f32);
    }
    true
}
