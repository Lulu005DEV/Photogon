//! Small pictures of text in a font, for the font list.

use super::FontLibrary;
use crate::color::Rgba8;
use crate::doc::TextSpec;
use crate::tile::TILE;

/// Straight alpha RGBA pixels, cropped to the ink.
pub struct Sample {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

impl FontLibrary {
    /// `text` set in `family` at `size`, or `None` when nothing is drawn.
    pub fn sample(&mut self, family: &str, text: &str, size: f32, color: Rgba8) -> Option<Sample> {
        let spec = TextSpec {
            text: text.to_owned(),
            family: family.to_owned(),
            size,
            color,
            ..TextSpec::default()
        };
        let plane = self.render(&spec);
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for c in plane.coords() {
            for y in c.y * TILE..(c.y + 1) * TILE {
                for x in c.x * TILE..(c.x + 1) * TILE {
                    if plane.get(x, y)[3] > 0 {
                        (x0, y0) = (x0.min(x), y0.min(y));
                        (x1, y1) = (x1.max(x), y1.max(y));
                    }
                }
            }
        }
        if x1 < x0 {
            return None;
        }
        let (width, height) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
        let mut rgba = Vec::with_capacity(width * height * 4);
        for y in y0..=y1 {
            for x in x0..=x1 {
                rgba.extend_from_slice(&plane.get(x, y));
            }
        }
        Some(Sample {
            width,
            height,
            rgba,
        })
    }
}
