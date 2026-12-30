//! What a TIFF says about its samples.

use std::ops::Range;

use tiff::tags::Tag;

use super::Reader;
use crate::doc::MAX_EDGE;
use crate::io::psd::raw;

/// What a sample next to the colors is.
pub const ASSOCIATED: u16 = 1;
const STRAIGHT: u16 = 2;

/// Where the first list of tags says what the numbers mean, and what it says.
pub fn kind_at(bytes: &[u8]) -> Option<(Range<usize>, u16)> {
    let little = bytes.starts_with(b"II*\0");
    if !little && !bytes.starts_with(b"MM\0*") {
        return None;
    }
    let two = |at: usize| {
        let b: [u8; 2] = bytes.get(at..at + 2)?.try_into().ok()?;
        Some(if little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let b: [u8; 4] = bytes.get(4..8)?.try_into().ok()?;
    let list = if little {
        u32::from_le_bytes(b)
    } else {
        u32::from_be_bytes(b)
    } as usize;
    let entries = (0..usize::from(two(list)?)).map(|i| list + 2 + 12 * i);
    let at = entries
        .take_while(|at| at + 12 <= bytes.len())
        .find(|at| two(*at) == Some(262))?;
    Some((at + 8..at + 10, two(at + 8)?))
}

/// What the file says about its samples.
pub struct Facts {
    pub width: u32,
    pub height: u32,
    pub wide: usize,
    /// TIFF's number for what the colors are.
    pub kind: u16,
    pub samples: usize,
    /// Each channel is stored on its own.
    pub planar: bool,
    pub extras: Vec<u16>,
    /// Inks that are not cyan, magenta, yellow and black.
    pub separate: bool,
    pub names: Vec<String>,
}

impl Facts {
    pub fn read(d: &mut Reader, kind: u16) -> Option<Self> {
        let (width, height) = d.dimensions().ok()?;
        let mut all = |tag| d.find_tag_unsigned_vec::<u16>(tag).ok().flatten();
        let one = |v: Option<Vec<u16>>| v.and_then(|v| v.first().copied());
        let samples = usize::from(one(all(Tag::SamplesPerPixel)).unwrap_or(1));
        let bits = all(Tag::BitsPerSample)?;
        let whole = all(Tag::SampleFormat).is_none_or(|f| f.iter().all(|v| matches!(v, 1 | 2)));
        if !whole || !matches!(bits.first(), Some(8 | 16)) || bits.iter().any(|b| *b != bits[0]) {
            return None;
        }
        let inks = usize::from(one(all(Tag::Unknown(334))).unwrap_or(4));
        let set = one(all(Tag::Unknown(332)));
        let separate = kind == 5 && (set == Some(2) || inks != 4 || samples < 4);
        let own = match kind {
            0 | 1 => 1,
            2 | 8 | 9 => 3,
            5 if !separate => 4,
            5 => samples,
            _ => return None,
        };
        let extras = match all(Tag::ExtraSamples) {
            Some(list) => list,
            // Four samples without a word are RGB with transparency.
            None if kind < 5 => return None,
            None => vec![0; samples.checked_sub(own)?],
        };
        let planar = one(all(Tag::PlanarConfiguration)) == Some(2);
        let names = d.get_tag_u8_vec(Tag::Unknown(333)).unwrap_or_default();
        let names = names.split(|b| *b == 0).filter(|n| !n.is_empty());
        let fits = extras.len() < samples && (separate || own + extras.len() == samples);
        fits.then(|| Self {
            width,
            height,
            wide: usize::from(bits[0] / 8),
            kind,
            samples,
            planar,
            extras,
            separate,
            names: names
                .map(|n| String::from_utf8_lossy(n).into_owned())
                .collect(),
        })
    }

    /// How many of the samples are colors.
    pub fn own(&self) -> usize {
        self.samples - self.extras.len()
    }

    /// The other readers would lose something of the picture.
    pub fn wanted(&self) -> bool {
        let sides = (1..=MAX_EDGE).contains(&self.width) && (1..=MAX_EDGE).contains(&self.height);
        let channels = self.extras.len() > 1 || self.extras.first() == Some(&0);
        sides && (self.kind >= 5 || channels)
    }

    pub fn mode(&self) -> u16 {
        match self.kind {
            0 | 1 => raw::GRAY,
            5 if self.separate => raw::MULTICHANNEL,
            5 => raw::CMYK,
            8 | 9 => raw::LAB,
            _ => raw::RGB,
        }
    }

    /// The sample that says how much of each pixel there is.
    pub fn clear(&self) -> Option<usize> {
        let at = |e: &u16| matches!(*e, ASSOCIATED | STRAIGHT);
        self.extras.iter().position(at).map(|i| self.own() + i)
    }
}
