//! Resizing a picture on its way out. The document is not touched: the
//! flattened picture is resampled into a new one-layer document, which the
//! encoders then write like any other.

use kurbo::Affine;

use super::IoError;
use crate::composite::flatten_px;
use crate::doc::{Document, Layer, MAX_EDGE};
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::tile::Pixels;
use crate::transform::{
    Method, detail_mask, premultiply, resample, transform_mask, transform_plane, unpremultiply,
};

/// The size an export is written at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Resize {
    #[default]
    Original,
    /// A share of the original size; 100 changes nothing.
    Percent(u32),
    /// This many pixels wide; the height follows.
    Width(u32),
    /// This many pixels high; the width follows.
    Height(u32),
    /// As large as possible inside the box, keeping the proportions.
    Fit { width: u32, height: u32 },
}

impl Resize {
    /// The size, in pixels, that a `width` × `height` picture becomes.
    pub fn size(self, width: u32, height: u32) -> (u32, u32) {
        let (w, h) = (f64::from(width.max(1)), f64::from(height.max(1)));
        let side = |v: f64| v.round().clamp(1.0, f64::from(MAX_EDGE)) as u32;
        let by = |scale: f64| (side(w * scale), side(h * scale));
        match self {
            Self::Original => (width, height),
            Self::Percent(p) => by(f64::from(p) / 100.0),
            Self::Width(v) => by(f64::from(v) / w),
            Self::Height(v) => by(f64::from(v) / h),
            Self::Fit {
                width: bw,
                height: bh,
            } => by((f64::from(bw) / w).min(f64::from(bh) / h)),
        }
    }

    /// True when a `width` × `height` picture keeps its size.
    pub fn is_none(self, width: u32, height: u32) -> bool {
        self.size(width, height) == (width, height)
    }

    /// A short name for file names and lists, such as `200%` or `1024w`.
    pub fn label(self) -> String {
        match self {
            Self::Original => "original size".into(),
            Self::Percent(p) => format!("{p}%"),
            Self::Width(v) => format!("{v} px wide"),
            Self::Height(v) => format!("{v} px high"),
            Self::Fit { width, height } => format!("inside {width} × {height}"),
        }
    }
}

impl Resize {
    /// What to add to a file name so that sizes do not overwrite each other:
    /// `@2x` for 200%, `_800w` for a width, nothing for the original size.
    pub fn suffix(self) -> String {
        match self {
            Self::Original => String::new(),
            Self::Percent(p) if p >= 100 && p % 100 == 0 => format!("@{}x", p / 100),
            Self::Percent(p) => format!("_{p}pct"),
            Self::Width(v) => format!("_{v}w"),
            Self::Height(v) => format!("_{v}h"),
            Self::Fit { width, height } => format!("_fit{width}x{height}"),
        }
    }
}

/// The flattened picture of `doc` at `width` × `height` pixels, as a document
/// of one layer in RGB mode (the mode's limits are already applied to the
/// pixels). Resolution, profile and metadata are kept.
pub fn resized(
    doc: &Document,
    width: u32,
    height: u32,
    method: Method,
) -> Result<Document, IoError> {
    let too_big = || IoError::Unsupported("the resized picture would be too large".into());
    if !(1..=MAX_EDGE).contains(&width) || !(1..=MAX_EDGE).contains(&height) {
        return Err(too_big());
    }
    let source: Vec<_> = flatten_px(doc).into_iter().map(premultiply).collect();
    let map = Affine::scale_non_uniform(
        f64::from(width) / f64::from(doc.width),
        f64::from(height) / f64::from(doc.height),
    );
    let area = |w: u32, h: u32| f64::from(w) * f64::from(h);
    let factor = (area(width, height) / area(doc.width, doc.height)).sqrt();
    let quality = method.quality(factor);
    let (area, pixels) = resample(&source, doc.canvas(), map, quality);
    let wanted = IRect::new(0, 0, width as i32, height as i32);
    if area != wanted || pixels.len() != wanted.area() {
        return Err(too_big());
    }
    let pixels: Vec<_> = pixels.into_iter().map(unpremultiply).collect();
    let mut out = Document::empty(width, height);
    out.depth = doc.depth;
    out.info = doc.info.clone();
    out.info.mode = ColorMode::Rgb;
    out.info.linear = false;
    if !doc.is_rgb() && !doc.is_light() {
        out.info.icc = None;
    }
    let mut layer = Layer::raster(out.allocate_id(), "Picture");
    layer.write_canvas(wanted, &pixels);
    let id = out.insert_top(layer);
    if method.settle(factor) == Method::PreserveDetails && factor > 1.0 {
        crate::filter::apply_to_layer(&mut out, id, detail_mask(factor));
    }
    Ok(out)
}

/// Resamples the layers and channels of a flat picture in its own values.
pub(super) fn scale(
    doc: &mut Document,
    width: u32,
    height: u32,
    method: Method,
) -> Result<(), IoError> {
    if !(1..=MAX_EDGE).contains(&width) || !(1..=MAX_EDGE).contains(&height) {
        return Err(IoError::Unsupported(
            "the resized picture would be too large".into(),
        ));
    }
    let (across, down) = (
        f64::from(width) / f64::from(doc.width),
        f64::from(height) / f64::from(doc.height),
    );
    let map = Affine::scale_non_uniform(across, down);
    let factor = (across * down).sqrt();
    let quality = method.quality(factor);
    let from = doc.canvas();
    for id in doc.root().to_vec() {
        let Some(layer) = doc.layer_mut(id) else {
            continue;
        };
        let mut whole = Pixels::new(layer.pixels.store());
        whole.write_inks(from, &layer.read_whole(from));
        layer.pixels = transform_plane(&whole, from, map, quality);
        layer.props.offset = (0, 0);
        if method.settle(factor) == Method::PreserveDetails && factor > 1.0 {
            crate::filter::apply_to_layer(doc, id, detail_mask(factor));
        }
    }
    for channel in &mut doc.channels {
        channel.plane = transform_mask(&channel.plane, map, quality);
    }
    (doc.width, doc.height) = (width, height);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_works_out_its_size() {
        assert_eq!(Resize::Original.size(300, 200), (300, 200));
        assert_eq!(Resize::Percent(50).size(300, 200), (150, 100));
        assert_eq!(Resize::Percent(200).size(300, 200), (600, 400));
        assert_eq!(Resize::Width(90).size(300, 200), (90, 60));
        assert_eq!(Resize::Height(50).size(300, 200), (75, 50));
    }

    #[test]
    fn fit_keeps_the_proportions_inside_the_box() {
        let fit = |w, h| Resize::Fit {
            width: w,
            height: h,
        };
        assert_eq!(fit(100, 100).size(300, 200), (100, 67));
        assert_eq!(fit(1000, 100).size(300, 200), (150, 100));
        assert_eq!(fit(600, 600).size(300, 200), (600, 400));
    }

    #[test]
    fn sizes_never_reach_zero_or_pass_the_limit() {
        assert_eq!(Resize::Percent(0).size(300, 200), (1, 1));
        assert_eq!(Resize::Width(1).size(1000, 10), (1, 1));
        assert_eq!(Resize::Percent(100_000).size(300, 200).0, MAX_EDGE);
    }

    #[test]
    fn suffixes_tell_the_sizes_apart() {
        assert_eq!(Resize::Original.suffix(), "");
        assert_eq!(Resize::Percent(200).suffix(), "@2x");
        assert_eq!(Resize::Percent(50).suffix(), "_50pct");
        assert_eq!(Resize::Width(800).suffix(), "_800w");
        assert_eq!(Resize::Height(600).suffix(), "_600h");
        assert_eq!(
            Resize::Fit {
                width: 4,
                height: 3
            }
            .suffix(),
            "_fit4x3"
        );
    }

    #[test]
    fn the_original_size_is_recognised() {
        assert!(Resize::Original.is_none(7, 9));
        assert!(Resize::Percent(100).is_none(7, 9));
        assert!(!Resize::Percent(99).is_none(700, 900));
    }
}
