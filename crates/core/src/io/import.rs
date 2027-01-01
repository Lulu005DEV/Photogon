//! Flat image import (PNG, JPEG, WebP, BMP, GIF, TIFF). A GIF or WebP with
//! several frames, and a TIFF with several pages, opens with a layer for each.

use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};

use super::frames::{self, Animation};
use super::layered;
use super::{IoError, Loaded, decode, heic, jpeg_in, meta, tiff_in};
use crate::depth::Depth;
use crate::doc::{DEFAULT_DPI, DocInfo, MAX_EDGE};

pub fn image_file(path: &Path) -> Result<Loaded, IoError> {
    image_bytes(std::fs::read(path)?, path)
}

/// A picture file held in memory; `path` gives its name and, for a format
/// that cannot be told from its bytes, its kind.
pub fn image_bytes(mut bytes: Vec<u8>, path: &Path) -> Result<Loaded, IoError> {
    // Such a photo may well be called .jpg after a detour.
    if heic::is_heic(&bytes) {
        return heic::open(&bytes, path);
    }
    if let Some(loaded) = tiff_in::open(&mut bytes) {
        return Ok(loaded);
    }
    let mut reader = ImageReader::new(Cursor::new(&bytes)).with_guessed_format()?;
    if reader.format().is_none()
        && let Ok(from_name) = ImageFormat::from_path(path)
    {
        // TGA files have no signature to recognise them by.
        reader.set_format(from_name);
    }
    let format = reader.format();
    let mut decoder = reader.into_decoder()?;
    let (w, h) = decoder.dimensions();
    if w > MAX_EDGE || h > MAX_EDGE {
        return Err(IoError::Unsupported(format!(
            "the image is {w}×{h}; the largest supported edge is {MAX_EDGE}"
        )));
    }
    let mut warnings = Vec::new();
    if format == Some(ImageFormat::Jpeg) && cut_short(&bytes) {
        warnings.push(
            "The file is damaged or cut short, so part of the picture may be missing or gray."
                .into(),
        );
    }
    let name = path
        .file_stem()
        .map_or_else(|| "Layer 1".into(), |s| s.to_string_lossy().into_owned());
    if let Some(animation) = animation(format, &bytes)? {
        return Ok(animation_document(animation));
    }
    let icc = decoder.icc_profile()?;
    let decoder_exif = decoder.exif_metadata()?;
    let orientation = decoder.orientation()?;
    let inks = (format == Some(ImageFormat::Jpeg)).then(|| jpeg_in::inks(&bytes));
    let mut doc = if let Some(mut four) = inks.flatten() {
        four.apply_orientation(orientation);
        jpeg_in::document(&four, &name)
    } else {
        let mut image = DynamicImage::from_decoder(decoder)?;
        image.apply_orientation(orientation);
        decode::document(image, &name, format)
    };
    if format == Some(ImageFormat::Tiff) {
        let (pages, mut notes) = frames::tiff_pages(&bytes);
        warnings.append(&mut notes);
        if !pages.is_empty() {
            if let Some(first) = doc.active_layer_mut() {
                first.props.name = "Page 1".into();
            }
            let first = doc.active;
            let size = pages.iter().fold((doc.width, doc.height), |(w, h), p| {
                (w.max(p.width), h.max(p.height))
            });
            layered::append(&mut doc, pages, false);
            doc.active = first;
            (doc.width, doc.height) = size;
        }
    }
    let mut found = meta::read(&bytes, format_extension(format));
    warnings.append(&mut found.notes);
    if found.meta.exif.is_empty() {
        found.meta.exif = decoder_exif.unwrap_or_default();
    }
    if orientation != Orientation::NoTransforms {
        meta::exif::reset_orientation(&mut found.meta.exif);
    }
    doc.info = DocInfo {
        dpi: found.dpi.map_or(DEFAULT_DPI, DocInfo::clean_dpi),
        meta: Arc::new(found.meta),
        icc: super::icc::vet(icc.or(found.icc.take()), &doc.info.mode, &mut warnings),
        linear: doc.info.linear,
        mode: doc.info.mode.clone(),
        ..DocInfo::default()
    };
    super::psd::paths_of_flat(&found.records, &mut doc);
    doc.name_opened();
    Ok(Loaded::new(doc, warnings))
}

/// A TIFF with its layers: Photogon's own first, then those of Photoshop.
/// `kind` is its number for what the colors are.
pub(super) fn with_layers(bytes: &[u8], kind: u16) -> Option<Loaded> {
    let own = meta::tiff::project(bytes).and_then(|p| super::project::from_bytes(p).ok());
    if own.is_some() {
        return own;
    }
    let mut loaded = meta::tiff::layers(bytes, kind)?.ok()?;
    about(&mut loaded, bytes);
    Some(loaded)
}

/// What a TIFF says about its picture, in tags of its own.
pub(super) fn about(loaded: &mut Loaded, bytes: &[u8]) {
    let found = meta::read(bytes, "tif");
    let info = &mut loaded.doc.info;
    info.dpi = found.dpi.map_or(info.dpi, DocInfo::clean_dpi);
    if !found.meta.xmp.is_empty() {
        info.meta = Arc::new(found.meta);
    }
}

/// The extension the metadata readers are keyed by.
fn format_extension(format: Option<ImageFormat>) -> &'static str {
    match format {
        Some(ImageFormat::Png) => "png",
        Some(ImageFormat::Jpeg) => "jpg",
        Some(ImageFormat::Tiff) => "tif",
        _ => "",
    }
}

/// Whether a JPEG stops before its end: its data runs out with no end mark
/// after the last scan. The decoder fills the rest with gray.
fn cut_short(jpeg: &[u8]) -> bool {
    // Marks inside embedded previews do not count, so the segments before the
    // first scan are stepped over by their lengths.
    let mut at = 2;
    while let Some([0xff, kind]) = jpeg.get(at..at + 2) {
        let length = match jpeg.get(at + 2..at + 4) {
            Some(b) => usize::from(u16::from_be_bytes([b[0], b[1]])),
            None => return true,
        };
        at += 2 + length;
        if *kind == 0xda {
            let end = jpeg.get(at..).unwrap_or_default();
            return !end.windows(2).any(|w| w == [0xff, 0xd9]);
        }
    }
    false
}

/// The frames of a GIF or WebP when there is more than one.
fn animation(format: Option<ImageFormat>, bytes: &[u8]) -> Result<Option<Animation>, IoError> {
    let found = match format {
        Some(ImageFormat::Gif) => Some(frames::gif(bytes)?),
        Some(ImageFormat::WebP) => frames::webp(bytes)?,
        _ => None,
    };
    Ok(found.filter(|a| a.pictures.len() > 1))
}

/// A layer for each frame, and a timeline in which every frame shows its own
/// layer for as long as the file said.
fn animation_document(animation: Animation) -> Loaded {
    let Animation {
        pictures,
        notes,
        loops,
    } = animation;
    let delays: Vec<u32> = pictures.iter().map(|p| p.delay_ms).collect();
    // `stack` only fails without pictures, which `animation` has ruled out.
    let Some(layered::Stack { mut doc, ids }) = layered::stack(pictures, Depth::Eight) else {
        return Loaded {
            before: None,
            doc: crate::doc::Document::new(1, 1, None),
            warnings: notes,
        };
    };
    for (n, delay) in delays.into_iter().enumerate() {
        for (i, id) in ids.iter().enumerate() {
            if let Some(layer) = doc.layer_mut(*id) {
                layer.props.visible = i == n;
            }
        }
        doc.add_frame(usize::MAX, delay);
    }
    doc.show_frame(0);
    doc.set_loops(loops);
    Loaded {
        before: None,
        doc,
        warnings: notes,
    }
}

#[cfg(test)]
mod tests {
    use super::cut_short;

    #[test]
    fn a_jpeg_without_its_end_is_noticed() {
        let whole = [
            0xff, 0xd8, 0xff, 0xe0, 0, 4, 0xff, 0xd9, 0xff, 0xda, 0, 2, 1, 2, 3, 0xff, 0xd9,
        ];
        assert!(!cut_short(&whole));
        assert!(cut_short(&whole[..15]));
        assert!(cut_short(&whole[..5]));
    }
}
