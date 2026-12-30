//! Making the picture an export writes out of the document: its size, the
//! canvas around it, what lies behind it, and its colors.

use std::borrow::Cow;

use super::options::Options;
use super::{ExportFormat, IoError, resize};
use crate::blend::{BlendMode, over};
use crate::cms::{Intent, Profile};
use crate::color::{Rgba8, to_f32};
use crate::composite::{flatten_px, render_whole};
use crate::doc::{Document, Layer, MAX_EDGE};
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::tile::Pixels;

/// Whether files of this format hold the numbers of a picture in `mode` as
/// they are. The others hold the RGB picture it shows.
pub fn keeps(mode: &ColorMode, format: ExportFormat) -> bool {
    let gray = matches!(mode, ColorMode::Gray | ColorMode::Bitmap);
    match format {
        ExportFormat::Tiff | ExportFormat::Pdf => {
            gray || matches!(
                mode,
                ColorMode::Cmyk | ColorMode::Lab | ColorMode::Multichannel
            )
        }
        ExportFormat::Jpeg(_) => gray || *mode == ColorMode::Cmyk,
        ExportFormat::Png => gray,
        _ => false,
    }
}

/// The pictures whose numbers are not red, green and blue.
fn other(mode: &ColorMode) -> bool {
    matches!(
        mode,
        ColorMode::Cmyk | ColorMode::Lab | ColorMode::Multichannel
    )
}

/// A document of one layer that holds the flattened picture.
fn flat(doc: &Document) -> Document {
    let mut out = Document::empty(doc.width, doc.height);
    out.depth = doc.depth;
    out.info = doc.info.clone();
    out.info.mode = ColorMode::Rgb;
    out.info.linear = false;
    if !doc.is_rgb() && !doc.is_light() {
        out.info.icc = None;
    }
    let mut layer = Layer::raster(out.allocate_id(), "Picture");
    layer.write_canvas(doc.canvas(), &flatten_px(doc));
    out.insert_top(layer);
    out
}

/// The same in the picture's own values, with its channels.
fn own(doc: &Document) -> Document {
    if doc.info.mode == ColorMode::Multichannel {
        return doc.clone();
    }
    let mut out = Document::empty(doc.width, doc.height);
    out.depth = doc.depth;
    out.info = doc.info.clone();
    let mut layer = Layer::raster(out.allocate_id(), "Picture");
    layer.pixels = Pixels::new(out.store());
    let canvas = doc.canvas();
    for top in (0..canvas.h).step_by(512) {
        let rect = IRect::new(0, top, canvas.w, 512.min(canvas.h - top));
        layer.write_whole(rect, &render_whole(doc, rect));
    }
    out.insert_top(layer);
    for c in doc.channels() {
        out.add_channel(Some(c.name.clone()), c.kind, c.plane.clone());
    }
    out
}

/// Lays the flat picture on `matte`.
fn lay(picture: &mut Document, matte: Rgba8) {
    let area = picture.canvas();
    let paper = [matte[0], matte[1], matte[2], 255];
    if other(&picture.info.mode) {
        let m = picture.own().whole(paper);
        let Some(layer) = picture.active_layer_mut().filter(|l| l.props.ink.is_none()) else {
            return;
        };
        let mut px = layer.read_whole(area);
        for p in &mut px {
            let a = p[3];
            for k in [0, 1, 2, 4] {
                p[k] = p[k] * a + m[k] * (1.0 - a);
            }
            p[3] = 1.0;
        }
        layer.write_whole(area, &px);
        return;
    }
    let mut pixels = flatten_px(picture);
    for p in &mut pixels {
        *p = over(to_f32(paper), *p, BlendMode::Normal);
    }
    if let Some(layer) = picture.active_layer_mut() {
        layer.write_canvas(area, &pixels);
    }
}

/// The document as it should be written. Borrowed when nothing has to change.
pub(super) fn picture<'a>(
    doc: &'a Document,
    format: ExportFormat,
    o: &Options,
) -> Result<Cow<'a, Document>, IoError> {
    let size = o.resize.size(doc.width, doc.height);
    let keeps = !o.srgb && keeps(&doc.info.mode, format);
    let canvas = o.canvas.filter(|c| *c != size);
    if size == (doc.width, doc.height) && canvas.is_none() && o.transparency && !o.srgb {
        return Ok(Cow::Borrowed(doc));
    }
    let same = size == (doc.width, doc.height);
    let mut picture = match (keeps && other(&doc.info.mode), same) {
        (true, true) => own(doc),
        (true, false) => {
            let mut own = own(doc);
            resize::scale(&mut own, size.0, size.1, o.method)?;
            own
        }
        (false, true) => flat(doc),
        (false, false) => resize::resized(doc, size.0, size.1, o.method)?,
    };
    if let Some((w, h)) = canvas {
        if !(1..=MAX_EDGE).contains(&w) || !(1..=MAX_EDGE).contains(&h) {
            return Err(IoError::Unsupported("the canvas would be too large".into()));
        }
        let (dx, dy) = (
            (picture.width as i32 - w as i32) / 2,
            (picture.height as i32 - h as i32) / 2,
        );
        crate::transform::crop(&mut picture, IRect::new(dx, dy, w as i32, h as i32), true);
    }
    if o.srgb && !picture.profile().is_srgb() {
        picture
            .convert_profile(&Profile::srgb(), Intent::RelativeColorimetric)
            .map_err(|e| IoError::Unsupported(e.to_string()))?;
    }
    if !o.transparency {
        lay(&mut picture, o.matte);
    }
    if keeps {
        // Gray was worked on as three equal numbers.
        picture.info.mode = doc.info.mode.clone();
    }
    Ok(Cow::Owned(picture))
}

/// Whether the flattened picture has any see-through pixel.
pub fn see_through(doc: &Document) -> bool {
    doc.background().is_none() && flatten_px(doc).iter().any(|p| p[3] < 1.0 - 1e-4)
}
