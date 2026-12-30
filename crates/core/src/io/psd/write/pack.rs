//! Channels packed the way Photoshop packs them: runs of equal bytes at 8
//! bits, and Zip over the differences between neighbours above that.

use flate2::Compression;
use flate2::write::ZlibEncoder;
use std::io::Write;

use super::out::Out;

/// One row of bytes, as PackBits.
pub fn runs(row: &[u8], out: &mut Vec<u8>) {
    let mut at = 0;
    while at < row.len() {
        let same = row[at..].iter().take(128).take_while(|b| **b == row[at]);
        let same = same.count();
        if same >= 3 || (same == 2 && at + 2 == row.len()) {
            out.push((257 - same) as u8);
            out.push(row[at]);
            at += same;
            continue;
        }
        // Up to the next three equal bytes.
        let from = at;
        while at < row.len() && at - from < 128 {
            let next = row.get(at..at + 3);
            if next.is_some_and(|n| n[0] == n[1] && n[1] == n[2]) {
                break;
            }
            at += 1;
        }
        out.push((at - from - 1) as u8);
        out.extend_from_slice(&row[from..at]);
    }
}

/// How the numbers of a channel lie in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bits {
    Eight,
    Sixteen,
    Float,
}

impl Bits {
    pub fn count(self) -> u16 {
        match self {
            Self::Eight => 8,
            Self::Sixteen => 16,
            Self::Float => 32,
        }
    }

    /// One row of values from 0 to 1 as the file's bytes.
    pub fn row(self, values: &[f32], out: &mut Vec<u8>) {
        match self {
            Self::Eight => out.extend(
                values
                    .iter()
                    .map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8),
            ),
            Self::Sixteen => {
                for v in values {
                    let v = (v.clamp(0.0, 1.0) * 65535.0 + 0.5) as u16;
                    out.extend(v.to_be_bytes());
                }
            }
            Self::Float => values.iter().for_each(|v| out.extend(v.to_be_bytes())),
        }
    }
}

/// Differences between neighbours in a row, which pack better.
fn differences(row: &mut [u8], bits: Bits) {
    match bits {
        Bits::Eight => (1..row.len())
            .rev()
            .for_each(|i| row[i] = row[i].wrapping_sub(row[i - 1])),
        Bits::Sixteen => {
            let at = |r: &[u8], i: usize| u16::from_be_bytes([r[i], r[i + 1]]);
            for i in (2..row.len()).step_by(2).rev() {
                let v = at(row, i).wrapping_sub(at(row, i - 2));
                row[i..i + 2].copy_from_slice(&v.to_be_bytes());
            }
        }
        Bits::Float => {
            // The first bytes of all the numbers, then the second ones, …
            let count = row.len() / 4;
            let old = row.to_vec();
            for (i, number) in old.chunks_exact(4).enumerate() {
                (0..4).for_each(|k| row[k * count + i] = number[k]);
            }
            (1..row.len())
                .rev()
                .for_each(|i| row[i] = row[i].wrapping_sub(row[i - 1]));
        }
    }
}

/// A channel of a layer: how it is packed (two bytes), then the rows.
/// `bytes` holds `rows` rows one after another.
pub fn channel(mut bytes: Vec<u8>, rows: usize, bits: Bits, wide: bool) -> Vec<u8> {
    let mut out = Out::default();
    let long = bytes.len().checked_div(rows).unwrap_or(0);
    if long == 0 {
        out.u16(0);
        return out.bytes;
    }
    if bits == Bits::Eight {
        out.u16(1);
        let (sizes, data) = packed_rows(&bytes, long);
        sizes.iter().for_each(|s| entry(&mut out, *s, wide));
        out.put(&data);
        return out.bytes;
    }
    out.u16(3);
    bytes
        .chunks_exact_mut(long)
        .for_each(|row| differences(row, bits));
    let mut zip = ZlibEncoder::new(Vec::new(), Compression::default());
    // Writing to memory does not fail.
    let _ = zip.write_all(&bytes);
    out.put(&zip.finish().unwrap_or_default());
    out.bytes
}

/// The length of one packed row.
pub fn entry(out: &mut Out, size: usize, wide: bool) {
    if wide {
        out.u32(size as u32);
    } else {
        out.u16(size as u16);
    }
}

/// Rows of `long` bytes packed, with the length of each.
pub fn packed_rows(bytes: &[u8], long: usize) -> (Vec<usize>, Vec<u8>) {
    let mut data = Vec::with_capacity(bytes.len() / 2);
    let sizes = bytes.chunks_exact(long).map(|row| {
        let from = data.len();
        runs(row, &mut data);
        data.len() - from
    });
    (sizes.collect(), data)
}

#[cfg(test)]
mod tests {
    use super::super::super::raw::{Cursor, picture};
    use super::*;

    fn back(bytes: &[u8], bits: Bits, w: usize, h: usize) -> Vec<f32> {
        let mut c = Cursor::new(bytes);
        let packing = c.u16().unwrap();
        picture::plane(c, packing, bits.count(), w, h)
    }

    #[test]
    fn every_depth_comes_back() {
        let (w, h) = (300, 3);
        let value = |i: usize| match i {
            0..=200 => 0.25,
            _ => (i * 37 % 101) as f32 / 100.0,
        };
        let values: Vec<f32> = (0..w * h).map(value).collect();
        for bits in [Bits::Eight, Bits::Sixteen, Bits::Float] {
            let mut bytes = Vec::new();
            bits.row(&values, &mut bytes);
            let read = back(&channel(bytes, h, bits, false), bits, w, h);
            let far = values.iter().zip(&read).map(|(a, b)| (a - b).abs());
            let far = far.fold(0.0f32, f32::max);
            assert!(far < 0.003, "{bits:?}: {far}");
        }
    }

    #[test]
    fn runs_are_short() {
        let mut out = Vec::new();
        runs(&[5; 300], &mut out);
        assert_eq!(out, [129, 5, 129, 5, 213, 5]);
        let mut out = Vec::new();
        runs(&[1, 2, 3, 3, 3, 9], &mut out);
        assert_eq!(out, [1, 1, 2, 254, 3, 0, 9]);
    }
}
