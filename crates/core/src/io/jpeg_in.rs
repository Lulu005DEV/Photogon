//! JPEG files in CMYK, which keep their own four numbers.

use image::{DynamicImage, RgbaImage};
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::doc::{Document, Layer, MAX_EDGE};
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::tile::{InkPx, Pixels};

/// How many channels the file has, and whether a program of Adobe's or one
/// that follows them wrote it.
fn facts(jpeg: &[u8]) -> Option<(u8, bool)> {
    let mut at = 2;
    let mut adobe = false;
    loop {
        let &[0xff, kind, a, b] = jpeg.get(at..at + 4)? else {
            return None;
        };
        let inside = jpeg.get(at + 4..)?;
        match kind {
            // Every start of a frame, without the tables that share the range.
            0xc0..=0xcf if !matches!(kind, 0xc4 | 0xc8 | 0xcc) => {
                return Some((*inside.get(5)?, adobe));
            }
            0xee => adobe |= inside.starts_with(b"Adobe"),
            0xda => return None,
            _ => {}
        }
        at += 2 + usize::from(u16::from_be_bytes([a, b]));
    }
}

/// The four inks of each pixel as light, if that is what the file has.
pub(super) fn inks(jpeg: &[u8]) -> Option<DynamicImage> {
    let (4, adobe) = facts(jpeg)? else {
        return None;
    };
    let options = DecoderOptions::default()
        .set_max_width(MAX_EDGE as usize)
        .set_max_height(MAX_EDGE as usize)
        .jpeg_set_out_colorspace(ColorSpace::CMYK);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(jpeg), options);
    let mut data = decoder.decode().ok()?;
    let (w, h) = decoder.dimensions()?;
    // Photoshop writes light. Everybody else means amounts of ink.
    if !adobe {
        data.iter_mut().for_each(|v| *v = !*v);
    }
    let four = RgbaImage::from_raw(w as u32, h as u32, data)?;
    Some(DynamicImage::ImageRgba8(four))
}

/// A one-layer CMYK document from what `inks` gave.
pub(super) fn document(four: &DynamicImage, name: &str) -> Document {
    let (w, h) = (four.width(), four.height());
    let mut doc = Document::empty(w, h);
    doc.info.mode = ColorMode::Cmyk;
    let mut layer = Layer::raster(doc.allocate_id(), name);
    layer.pixels = Pixels::new(doc.store());
    let data = four.as_bytes();
    let row = w as usize * 4;
    for top in (0..h).step_by(256) {
        let high = 256.min(h - top);
        let part = &data[top as usize * row..(top + high) as usize * row];
        let light = |v: u8| f32::from(v) / 255.0;
        let one = |p: &[u8]| [light(p[0]), light(p[1]), light(p[2]), 1.0, light(p[3])];
        let block: Vec<InkPx> = part.chunks_exact(4).map(one).collect();
        let rect = IRect::new(0, top as i32, w as i32, high as i32);
        layer.pixels.write_inks(rect, &block);
    }
    doc.insert_top(layer);
    doc
}
