//! A mask that was found by looking at the picture: the subject or the sky.
//! It is kept as a small picture, so it needs nothing to be found again.

use std::io::{Read, Write};
use std::sync::Arc;

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use serde::{Deserialize, Serialize};

/// The longer side of the picture of a mask, in pixels.
pub const FOUND_SIDE: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum What {
    Subject,
    Sky,
}

impl What {
    pub fn name(self) -> &'static str {
        match self {
            Self::Subject => "Subject",
            Self::Sky => "Sky",
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Packed", into = "Packed")]
pub struct Found {
    pub what: What,
    w: usize,
    h: usize,
    /// How much of it is at each place, 0 to 255.
    map: Arc<[u8]>,
}

impl std::fmt::Debug for Found {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Found({:?}, {} x {})", self.what, self.w, self.h)
    }
}

impl Found {
    /// `map` has a value from 0 to 1 for each place.
    pub fn new(what: What, (w, h): (usize, usize), map: &[f32]) -> Option<Self> {
        let map: Arc<[u8]> = map
            .iter()
            .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
            .collect();
        (map.len() == w * h && w * h > 0).then_some(Self { what, w, h, map })
    }

    pub(super) fn field(&self) -> super::area::Field {
        let values = self.map.iter().map(|v| f32::from(*v) / 255.0);
        super::area::Field::new(self.w, self.h, values.collect())
    }
}

/// How it is written to a file: compressed, as text.
#[derive(Serialize, Deserialize)]
struct Packed {
    what: What,
    w: usize,
    h: usize,
    map: String,
}

impl From<Found> for Packed {
    fn from(f: Found) -> Self {
        let mut zip = ZlibEncoder::new(Vec::new(), Compression::best());
        // Writing to memory cannot fail.
        let bytes = zip.write_all(&f.map).and_then(|()| zip.finish());
        let bytes = bytes.unwrap_or_default();
        Self {
            what: f.what,
            w: f.w,
            h: f.h,
            map: bytes.iter().map(|b| format!("{b:02x}")).collect(),
        }
    }
}

impl TryFrom<Packed> for Found {
    type Error = &'static str;

    fn try_from(p: Packed) -> Result<Self, Self::Error> {
        const BAD: &str = "a damaged mask";
        let size = p.w.checked_mul(p.h).filter(|n| (1..=1 << 24).contains(n));
        let size = size.ok_or(BAD)?;
        let digit = |c: u8| (c as char).to_digit(16);
        let byte = |d: &[u8]| Some((digit(d[0])? * 16 + digit(*d.get(1)?)?) as u8);
        let bytes: Option<Vec<u8>> = p.map.as_bytes().chunks(2).map(byte).collect();
        let mut map = Vec::new();
        let read = ZlibDecoder::new(&bytes.ok_or(BAD)?[..])
            .take(size as u64 + 1)
            .read_to_end(&mut map);
        if read.is_err() || map.len() != size {
            return Err(BAD);
        }
        Ok(Self {
            what: p.what,
            w: p.w,
            h: p.h,
            map: map.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_back_from_a_file_and_damage_is_noticed() {
        let map: Vec<f32> = (0..600).map(|i| (i % 30) as f32 / 29.0).collect();
        let Some(f) = Found::new(What::Sky, (30, 20), &map) else {
            panic!("the sizes agree");
        };
        let text = serde_json::to_string(&f).unwrap_or_default();
        assert_eq!(serde_json::from_str::<Found>(&text).ok(), Some(f.clone()));
        let field = f.field();
        assert!(field.at(0.01, 0.5) < 0.05 && field.at(0.99, 0.5) > 0.95);
        for bad in [
            text.replace("\"w\":30", "\"w\":31"),
            text.replace("78", "79"),
        ] {
            assert!(serde_json::from_str::<Found>(&bad).is_err());
        }
        assert!(Found::new(What::Sky, (30, 21), &map).is_none());
    }
}
