//! Brush pictures as PNG files.

use std::io::Cursor;

use image::{GrayImage, ImageFormat};

use super::mask_image::Mask;

impl Mask {
    pub fn to_png(&self) -> Option<Vec<u8>> {
        let img = GrayImage::from_raw(self.w, self.h, self.data.clone())?;
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, ImageFormat::Png).ok()?;
        Some(out.into_inner())
    }

    /// A picture read as greyscale, where white is full strength.
    pub fn from_png(bytes: &[u8]) -> Option<Self> {
        let img = image::load_from_memory_with_format(bytes, ImageFormat::Png).ok()?;
        let grey = img.to_luma8();
        Self::new(grey.width(), grey.height(), grey.into_raw())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_survives_a_png_round_trip() {
        let m = Mask::new(3, 2, vec![0, 50, 100, 150, 200, 255]).unwrap();
        let back = Mask::from_png(&m.to_png().unwrap()).unwrap();
        assert_eq!(m, back);
        assert!(Mask::from_png(b"not a png").is_none());
    }
}
