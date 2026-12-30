//! Turns a decoded picture into a document at the depth the file has.
//!
//! 16-bit files become 16-bit documents. Floating-point files (OpenEXR,
//! Radiance, 32-bit TIFF) become 32-bit documents. Floating-point files hold
//! linear light, so they are converted to the encoded values Photogon stores.

use image::{DynamicImage, ImageFormat};

use crate::color::to_f32;
use crate::depth::{Depth, Px};
use crate::doc::{Document, Layer};
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::tile::{Pixels, TILE};

/// A one-layer document holding the picture.
pub fn document(image: DynamicImage, name: &str, format: Option<ImageFormat>) -> Document {
    let (w, h) = (image.width(), image.height());
    let mut doc = Document::empty(w, h);
    if !image.color().has_color() {
        doc.info.mode = ColorMode::Gray;
    }
    let mut layer = Layer::raster(doc.allocate_id(), name);
    let depth = match image {
        DynamicImage::ImageLuma16(_)
        | DynamicImage::ImageLumaA16(_)
        | DynamicImage::ImageRgb16(_)
        | DynamicImage::ImageRgba16(_) => {
            let rgba = image.into_rgba16();
            let raw = rgba.as_raw();
            let get = |i: usize| -> Px { quad(raw, i).map(|v| f32::from(v) / 65535.0) };
            fill(&mut layer.pixels, Depth::Sixteen, w, h, get);
            Depth::Sixteen
        }
        DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_) => {
            let rgba = image.into_rgba32f();
            let raw = rgba.as_raw();
            let exr = format == Some(ImageFormat::OpenExr);
            let get = |i: usize| -> Px { float_pixel(quad(raw, i), exr) };
            fill(&mut layer.pixels, Depth::Float, w, h, get);
            Depth::Float
        }
        other => {
            let rgba = other.into_rgba8();
            let raw = rgba.as_raw();
            fill(&mut layer.pixels, Depth::Eight, w, h, |i| {
                to_f32(quad(raw, i))
            });
            Depth::Eight
        }
    };
    doc.depth = depth;
    doc.info.linear = depth == Depth::Float;
    doc.insert_top(layer);
    doc
}

pub(super) fn quad<T: Copy>(raw: &[T], i: usize) -> [T; 4] {
    [raw[4 * i], raw[4 * i + 1], raw[4 * i + 2], raw[4 * i + 3]]
}

/// A floating-point pixel, which is linear light, with straight alpha. OpenEXR
/// stores colour already multiplied by alpha, so that is divided out first.
fn float_pixel(mut p: [f32; 4], premultiplied: bool) -> Px {
    if premultiplied && p[3] > 0.0 && p[3] < 1.0 {
        let a = p[3];
        for c in &mut p[..3] {
            *c /= a;
        }
    }
    if p[3] <= 0.0 {
        return [0.0; 4];
    }
    p
}

/// Stores `get(pixel index)` into a new plane, one band of tiles at a time so
/// a large picture is never held as working pixels twice.
pub(super) fn fill(target: &mut Pixels, depth: Depth, w: u32, h: u32, get: impl Fn(usize) -> Px) {
    *target = Pixels::new(depth);
    let band = TILE as u32;
    let mut y = 0;
    while y < h {
        let rows = (h - y).min(band);
        let first = y as usize * w as usize;
        let data: Vec<Px> = (0..rows as usize * w as usize)
            .map(|i| get(first + i))
            .collect();
        target.write_rect(IRect::new(0, y as i32, w as i32, rows as i32), &data);
        y += rows;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exr_alpha_is_divided_out() {
        let p = float_pixel([0.25, 0.25, 0.25, 0.5], true);
        let straight = float_pixel([0.5, 0.5, 0.5, 0.5], false);
        assert_eq!(p, straight);
    }

    #[test]
    fn transparent_float_pixels_are_clean() {
        assert_eq!(float_pixel([0.3, 0.2, 0.1, 0.0], true), [0.0; 4]);
    }
}
