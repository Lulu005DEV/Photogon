//! A small reader for the first directory of an EXIF block.
//!
//! Only what Photogon shows or fixes is read: a few text fields and the
//! orientation tag. The block itself is kept untouched.

const ORIENTATION: u16 = 0x0112;
const TEXT_TAGS: [(u16, &str); 6] = [
    (0x010F, "Camera make"),
    (0x0110, "Camera model"),
    (0x0131, "Software"),
    (0x0132, "Date"),
    (0x013B, "Artist"),
    (0x8298, "Copyright"),
];

struct Entry {
    tag: u16,
    kind: u16,
    count: u32,
    /// Position of the four-byte value field.
    at: usize,
}

struct Block<'a> {
    data: &'a [u8],
    little: bool,
}

impl<'a> Block<'a> {
    fn new(data: &'a [u8]) -> Option<Self> {
        let little = match data.get(..2)? {
            b"II" => true,
            b"MM" => false,
            _ => return None,
        };
        let block = Self { data, little };
        (block.u16(2)? == 42).then_some(block)
    }

    fn u16(&self, at: usize) -> Option<u16> {
        let b: [u8; 2] = self.data.get(at..at + 2)?.try_into().ok()?;
        Some(if self.little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    }

    fn u32(&self, at: usize) -> Option<u32> {
        let b: [u8; 4] = self.data.get(at..at + 4)?.try_into().ok()?;
        Some(if self.little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    }

    fn entries(&self) -> Vec<Entry> {
        self.u32(4)
            .map_or_else(Vec::new, |at| self.entries_at(at as usize))
    }

    fn entries_at(&self, first: usize) -> Vec<Entry> {
        let count = self.u16(first).unwrap_or(0) as usize;
        (0..count)
            .filter_map(|i| {
                let at = first + 2 + i * 12;
                Some(Entry {
                    tag: self.u16(at)?,
                    kind: self.u16(at + 2)?,
                    count: self.u32(at + 4)?,
                    at: at + 8,
                })
            })
            .collect()
    }

    fn text(&self, e: &Entry) -> Option<String> {
        if e.kind != 2 {
            return None;
        }
        let len = e.count as usize;
        let start = if len <= 4 {
            e.at
        } else {
            self.u32(e.at)? as usize
        };
        let raw = self.data.get(start..start.checked_add(len)?)?;
        let text = String::from_utf8_lossy(raw);
        let text = text.trim_end_matches(['\0', ' ']).to_owned();
        (!text.is_empty()).then_some(text)
    }
}

/// How much light a photo was given: seconds times ISO over 100, by the
/// square of the f-number.
pub fn exposure(exif: &[u8]) -> Option<f64> {
    let block = Block::new(exif)?;
    let pointer = block.entries().into_iter().find(|e| e.tag == 0x8769)?;
    let entries = block.entries_at(block.u32(pointer.at)? as usize);
    let entry = |tag: u16| entries.iter().find(|e| e.tag == tag);
    let fraction = |tag: u16| {
        let e = entry(tag).filter(|e| e.kind == 5)?;
        let at = block.u32(e.at)? as usize;
        let (a, b) = (block.u32(at)?, block.u32(at + 4)?);
        (a > 0 && b > 0).then(|| f64::from(a) / f64::from(b))
    };
    let seconds = fraction(0x829A)?;
    let stop = fraction(0x829D).unwrap_or(1.0);
    let iso = entry(0x8827).and_then(|e| match e.kind {
        3 => block.u16(e.at).map(f64::from),
        _ => block.u32(e.at).map(f64::from),
    });
    Some(seconds * iso.unwrap_or(100.0) / 100.0 / (stop * stop))
}

/// Labelled text fields from the first directory, in a fixed order.
pub fn summary(exif: &[u8]) -> Vec<(&'static str, String)> {
    let Some(block) = Block::new(exif) else {
        return Vec::new();
    };
    let entries = block.entries();
    TEXT_TAGS
        .iter()
        .filter_map(|(tag, label)| {
            let entry = entries.iter().find(|e| e.tag == *tag)?;
            Some((*label, block.text(entry)?))
        })
        .collect()
}

/// The stored orientation, 1 (upright) to 8. Anything unreadable is 1.
pub fn orientation(exif: &[u8]) -> u16 {
    let Some(block) = Block::new(exif) else {
        return 1;
    };
    block
        .entries()
        .iter()
        .find(|e| e.tag == ORIENTATION && e.kind == 3)
        .and_then(|e| block.u16(e.at))
        .filter(|o| (1..=8).contains(o))
        .unwrap_or(1)
}

/// Sets the orientation to upright, for pictures that were turned on open.
pub fn reset_orientation(exif: &mut [u8]) {
    let Some(block) = Block::new(exif) else {
        return;
    };
    let Some(at) = block
        .entries()
        .iter()
        .find(|e| e.tag == ORIENTATION && e.kind == 3)
        .map(|e| e.at)
    else {
        return;
    };
    let upright = if block.little {
        1u16.to_le_bytes()
    } else {
        1u16.to_be_bytes()
    };
    if let Some(slot) = exif.get_mut(at..at + 2) {
        slot.copy_from_slice(&upright);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A little-endian block with Make "Acme" and orientation 6.
    fn sample() -> Vec<u8> {
        let mut b = b"II*\0".to_vec();
        b.extend_from_slice(&8u32.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        // Make: ASCII, 5 bytes, stored after the directory (offset 38).
        b.extend_from_slice(&0x010Fu16.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&5u32.to_le_bytes());
        b.extend_from_slice(&38u32.to_le_bytes());
        // Orientation: SHORT, 1 value, 6.
        b.extend_from_slice(&ORIENTATION.to_le_bytes());
        b.extend_from_slice(&3u16.to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes());
        b.extend_from_slice(&[6, 0, 0, 0]);
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(b"Acme\0");
        b
    }

    #[test]
    fn reads_text_and_orientation() {
        let b = sample();
        assert_eq!(summary(&b), vec![("Camera make", "Acme".to_owned())]);
        assert_eq!(orientation(&b), 6);
    }

    #[test]
    fn resets_the_orientation_only() {
        let mut b = sample();
        reset_orientation(&mut b);
        assert_eq!(orientation(&b), 1);
        assert_eq!(summary(&b).len(), 1);
    }

    #[test]
    fn garbage_is_ignored() {
        assert!(summary(b"not exif").is_empty());
        assert_eq!(orientation(&[]), 1);
        let mut junk = vec![1, 2, 3];
        reset_orientation(&mut junk);
        assert_eq!(junk, vec![1, 2, 3]);
    }
}
