//! The first list of tags of a TIFF, read by hand: data that is only bytes
//! comes out without a copy, and a list that lies about its sizes is noticed
//! before a reader asks for memory by them.

/// One tag: its number, how many bytes its data has and where that starts.
struct Entry {
    tag: u16,
    size: u64,
    at: usize,
    /// Its values are single bytes.
    bytes: bool,
}

/// A TIFF being read in its own byte order. Large ones have wider numbers.
struct Raw<'a> {
    data: &'a [u8],
    little: bool,
    large: bool,
}

impl Raw<'_> {
    fn number(&self, at: usize, wide: usize) -> Option<u64> {
        let part = self.data.get(at..at.checked_add(wide)?)?;
        let add = |sum: u64, b: &u8| (sum << 8) | u64::from(*b);
        Some(if self.little {
            part.iter().rev().fold(0, add)
        } else {
            part.iter().fold(0, add)
        })
    }

    fn entry(&self, at: usize) -> Option<Entry> {
        let word = if self.large { 8 } else { 4 };
        let kind = self.number(at + 2, 2)?;
        let each = match kind {
            1 | 2 | 6 | 7 => 1,
            3 | 8 => 2,
            4 | 9 | 11 | 13 => 4,
            _ => 8,
        };
        let size = self.number(at + 4, word)?.saturating_mul(each);
        // Little data stands where the way to it would be.
        let own = at + 4 + word;
        let place = if size <= word as u64 {
            own
        } else {
            usize::try_from(self.number(own, word)?).ok()?
        };
        Some(Entry {
            tag: self.number(at, 2)? as u16,
            size,
            at: place,
            bytes: each == 1,
        })
    }
}

fn entries(data: &[u8]) -> Option<Vec<Entry>> {
    let little = data.starts_with(b"II");
    if !little && !data.starts_with(b"MM") {
        return None;
    }
    let mut raw = Raw {
        data,
        little,
        large: false,
    };
    raw.large = match raw.number(2, 2)? {
        42 => false,
        43 => true,
        _ => return None,
    };
    let (start, word, count, each) = if raw.large {
        (8, 8, 8, 20)
    } else {
        (4, 4, 2, 12)
    };
    let list = usize::try_from(raw.number(start, word)?).ok()?;
    let many = raw.number(list, count)?.min(4096) as usize;
    let first = list.checked_add(count)?;
    Some(
        (0..many)
            .map_while(|i| raw.entry(first + i * each))
            .collect(),
    )
}

/// The data of a tag whose values are bytes.
pub fn bytes_of(data: &[u8], tag: u16) -> Option<&[u8]> {
    let list = entries(data)?;
    let entry = list.iter().find(|e| e.tag == tag && e.bytes)?;
    let end = entry.at.checked_add(usize::try_from(entry.size).ok()?)?;
    data.get(entry.at..end).filter(|d| !d.is_empty())
}

/// Whether all data the tags speak of can be in the file. Where it cannot, a
/// number in the list is wrong, and nobody should make room by it.
pub fn is_sound(data: &[u8]) -> bool {
    let fits = |e: &Entry| (e.at as u64).saturating_add(e.size) <= data.len() as u64;
    entries(data).is_none_or(|list| list.iter().all(fits))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One tag of `count` bytes, at the end of the file.
    fn file(count: u32) -> Vec<u8> {
        let mut out = b"II*\0\x08\0\0\0\x01\0".to_vec();
        out.extend(700u16.to_le_bytes());
        out.extend(7u16.to_le_bytes());
        out.extend(count.to_le_bytes());
        out.extend(26u32.to_le_bytes());
        out.extend([0; 4]);
        out.extend(b"twelve bytes");
        out
    }

    #[test]
    fn byte_data_comes_out_as_it_is() {
        assert_eq!(bytes_of(&file(12), 700), Some(&b"twelve bytes"[..]));
        assert_eq!(bytes_of(&file(12), 701), None);
        assert!(is_sound(&file(12)));
    }

    #[test]
    fn more_data_than_there_is_file_is_noticed() {
        for count in [13, 0x7fff_ffff, u32::MAX] {
            assert_eq!(bytes_of(&file(count), 700), None);
            assert!(!is_sound(&file(count)));
        }
        assert!(is_sound(b"not a TIFF"));
    }
}
