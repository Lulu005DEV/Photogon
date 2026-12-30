//! A picture that a filter keeps for itself: a depth map, a map that moves
//! pixels, or the bumps of a surface. Eight bits, one or more channels.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::geom::IRect;
use crate::tile::Plane;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sheet {
    pub width: u32,
    pub height: u32,
    /// How many numbers a pixel has.
    pub depth: u32,
    #[serde(with = "packed")]
    pub bytes: Arc<Vec<u8>>,
}

mod packed {
    use std::sync::Arc;

    use serde::de::Error as _;
    use serde::ser::Error as _;
    use serde::{Deserialize, Deserializer, Serializer};

    use crate::filter::liquify::packed::{bytes, text};

    pub fn serialize<S: Serializer>(raw: &Arc<Vec<u8>>, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&text(raw).map_err(S::Error::custom)?)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Arc<Vec<u8>>, D::Error> {
        let text = String::deserialize(from)?;
        Ok(Arc::new(bytes(&text).map_err(D::Error::custom)?))
    }
}

impl Sheet {
    pub fn new(width: u32, height: u32, depth: u32, bytes: Vec<u8>) -> Option<Self> {
        let fits = bytes.len() == width as usize * height as usize * depth as usize;
        (fits && width > 0 && height > 0 && depth > 0).then(|| Self {
            width,
            height,
            depth,
            bytes: Arc::new(bytes),
        })
    }

    /// What a mask or a channel holds of the canvas.
    pub fn of_plane(plane: &Plane<u8>, canvas: IRect) -> Option<Self> {
        let bytes = plane.read_rect(canvas);
        Self::new(canvas.w as u32, canvas.h as u32, 1, bytes)
    }

    /// Whether the numbers are all there; a file may say anything.
    pub fn is_sound(&self) -> bool {
        let need = u64::from(self.width) * u64::from(self.height) * u64::from(self.depth);
        need > 0 && self.bytes.len() as u64 >= need
    }

    /// One number of a pixel, 0 to 1; the edges go on outwards.
    pub fn at(&self, x: i32, y: i32, k: usize) -> f32 {
        let x = x.clamp(0, self.width as i32 - 1) as usize;
        let y = y.clamp(0, self.height as i32 - 1) as usize;
        let i = (y * self.width as usize + x) * self.depth as usize + k;
        f32::from(self.bytes.get(i).copied().unwrap_or(0)) / 255.0
    }

    /// The same between pixels; places count from the corner.
    pub fn between(&self, x: f32, y: f32, k: usize) -> f32 {
        let (x, y) = (x - 0.5, y - 0.5);
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let top = self.at(i, j, k) * (1.0 - fx) + self.at(i + 1, j, k) * fx;
        let low = self.at(i, j + 1, k) * (1.0 - fx) + self.at(i + 1, j + 1, k) * fx;
        top + (low - top) * fy
    }

    /// A smaller copy, for a preview `by` times as large.
    pub fn smaller(&self, by: f32) -> Self {
        let side = |v: u32| ((v as f32 * by).round() as u32).max(1);
        let (w, h) = (side(self.width), side(self.height));
        let (sx, sy) = (self.width as f32 / w as f32, self.height as f32 / h as f32);
        let mut bytes = Vec::with_capacity((w * h * self.depth) as usize);
        for y in 0..h {
            for x in 0..w {
                for k in 0..self.depth as usize {
                    let (x, y) = ((x as f32 + 0.5) * sx, (y as f32 + 0.5) * sy);
                    bytes.push((self.between(x, y, k) * 255.0).round() as u8);
                }
            }
        }
        Self {
            width: w,
            height: h,
            depth: self.depth,
            bytes: Arc::new(bytes),
        }
    }
}
