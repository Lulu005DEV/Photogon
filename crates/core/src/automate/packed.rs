//! Masks written as text, small enough for the settings file.

use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use serde::{Deserialize, Serialize};

use crate::geom::IRect;
use crate::paint::Mask;
use crate::tile::Plane;

/// An area of 8-bit values, packed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Packed {
    area: [i32; 4],
    data: String,
}

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn to_text(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for three in bytes.chunks(3) {
        let at = |i: usize| u32::from(three.get(i).copied().unwrap_or(0));
        let v = at(0) << 16 | at(1) << 8 | at(2);
        for k in 0..=three.len() {
            let letter = v >> (18 - 6 * k) & 63;
            out.push(char::from(LETTERS[letter as usize]));
        }
    }
    out
}

fn from_text(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    for four in text.as_bytes().chunks(4) {
        let mut v = 0u32;
        for k in 0..4 {
            let found = match four.get(k) {
                Some(c) => LETTERS.iter().position(|l| l == c)?,
                None => 0,
            };
            v = v << 6 | found as u32;
        }
        let bytes = v.to_be_bytes();
        out.extend(&bytes[1..four.len().max(1)]);
    }
    Some(out)
}

fn squeezed(values: &[u8]) -> Option<String> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::best());
    z.write_all(values).ok()?;
    Some(to_text(&z.finish().ok()?))
}

fn opened(text: &str, count: usize) -> Option<Vec<u8>> {
    let bytes = from_text(text)?;
    let mut out = Vec::new();
    // No more than there is room for, whatever a damaged file says.
    let mut z = ZlibDecoder::new(&bytes[..]).take(count as u64 + 1);
    z.read_to_end(&mut out).ok()?;
    (out.len() == count).then_some(out)
}

impl Packed {
    pub fn of(plane: &Plane<u8>) -> Option<Self> {
        let r = plane.content_bounds();
        let data = squeezed(&plane.read_rect(r))?;
        Some(Self {
            area: [r.x, r.y, r.w, r.h],
            data,
        })
    }

    fn rect(&self) -> Option<IRect> {
        let [x, y, w, h] = self.area;
        let fine = (0..=30_000).contains(&w) && (0..=30_000).contains(&h);
        fine.then_some(IRect::new(x, y, w, h))
    }

    pub fn plane(&self) -> Option<Plane<u8>> {
        let r = self.rect()?;
        let mut plane = Plane::new(0);
        plane.write_rect(r, &opened(&self.data, r.area())?);
        Some(plane)
    }

    /// The same for a picture `by` times as large, roughly.
    pub fn scaled(&self, by: f32) -> Option<Self> {
        let (r, plane) = (self.rect()?, self.plane()?);
        let at = |v: i32| (v as f32 * by).round() as i32;
        let to = IRect::new(at(r.x), at(r.y), at(r.w).max(1), at(r.h).max(1));
        let mut out = Plane::new(0);
        out.update_rect(to, |x, y, _| {
            let from = |v: i32| ((v as f32 + 0.5) / by).floor() as i32;
            plane.get(from(x), from(y))
        });
        Self::of(&out)
    }

    pub fn of_mask(m: &Mask) -> Option<Self> {
        Some(Self {
            area: [0, 0, m.w as i32, m.h as i32],
            data: squeezed(&m.data)?,
        })
    }

    pub fn mask(&self) -> Option<Mask> {
        let r = self.rect()?;
        Mask::new(r.w as u32, r.h as u32, opened(&self.data, r.area())?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_goes_there_and_back() {
        for n in 0..10usize {
            let bytes: Vec<u8> = (0..n).map(|i| (i * 77 + 3) as u8).collect();
            assert_eq!(from_text(&to_text(&bytes)), Some(bytes));
        }
        let mut plane = Plane::new(0);
        plane.write_rect(IRect::new(-5, 300, 40, 20), &[200; 800]);
        let packed = Packed::of(&plane).unwrap_or_else(|| panic!("not packed"));
        assert!(packed.data.len() < 60);
        let back = packed.plane().unwrap_or_default();
        assert_eq!((back.get(0, 310), back.get(40, 310)), (200, 0));
        let half = packed.scaled(0.5).and_then(|p| p.plane());
        assert_eq!(half.map(|p| p.content_bounds().w), Some(20));
    }
}
