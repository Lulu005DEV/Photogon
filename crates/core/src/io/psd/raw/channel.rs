//! One channel's data, given out a row at a time as numbers from 0 to 1.

use std::io::Read;

use flate2::read::ZlibDecoder;

use super::Cursor;

enum Source<'a> {
    Plain(Cursor<'a>),
    /// The length of every packed row, then the rows.
    Packed(Cursor<'a>, Cursor<'a>, bool),
    Zipped(Box<ZlibDecoder<&'a [u8]>>, bool),
    /// Nothing usable: every row is empty.
    None,
}

pub struct Rows<'a> {
    source: Source<'a>,
    bits: u16,
    width: usize,
    line: Vec<u8>,
}

/// Unpacks one PackBits row into `out`; what is missing stays as it was.
fn unpack(mut from: &[u8], out: &mut [u8]) {
    let mut at = 0;
    while let [head, rest @ ..] = from {
        let head = *head as i8;
        if head >= 0 {
            let n = head as usize + 1;
            let n = n.min(rest.len()).min(out.len() - at);
            out[at..at + n].copy_from_slice(&rest[..n]);
            from = &rest[n..];
            at += n;
        } else if head == -128 {
            from = rest;
        } else {
            let n = (1 - isize::from(head)) as usize;
            let n = n.min(out.len() - at);
            let Some((&v, rest)) = rest.split_first() else {
                return;
            };
            out[at..at + n].fill(v);
            from = rest;
            at += n;
        }
        if at >= out.len() {
            return;
        }
    }
}

/// Undoes "each value is stored as its difference from the one before".
fn add_up(line: &mut [u8], bits: u16, width: usize) {
    match bits {
        16 => {
            let mut last = 0u16;
            for b in line.chunks_exact_mut(2) {
                last = last.wrapping_add(u16::from_be_bytes([b[0], b[1]]));
                b.copy_from_slice(&last.to_be_bytes());
            }
        }
        32 => {
            // The four bytes of the numbers lie in four runs, one after the
            // other, with differences between neighbours.
            for i in 1..line.len() {
                line[i] = line[i].wrapping_add(line[i - 1]);
            }
            let apart = line.to_vec();
            for (x, b) in line.chunks_exact_mut(4).enumerate() {
                for (k, v) in b.iter_mut().enumerate() {
                    *v = apart[k * width + x];
                }
            }
        }
        _ => {
            for i in 1..line.len() {
                line[i] = line[i].wrapping_add(line[i - 1]);
            }
        }
    }
}

impl<'a> Rows<'a> {
    /// The rows of a layer's channel: a compression number, then the data.
    pub fn new(data: &'a [u8], bits: u16, width: usize, height: usize, wide: bool) -> Self {
        let mut c = Cursor::new(data);
        let packing = c.u16().unwrap_or(0);
        Self::of(c, packing, bits, width, height, wide)
    }

    pub fn of(
        mut c: Cursor<'a>,
        packing: u16,
        bits: u16,
        width: usize,
        height: usize,
        wide: bool,
    ) -> Self {
        let source = match packing {
            0 => Source::Plain(c),
            1 => {
                let table = height * if wide { 4 } else { 2 };
                match c.take(table) {
                    Some(lengths) => Source::Packed(Cursor::new(lengths), c, wide),
                    None => Source::None,
                }
            }
            2 | 3 => Source::Zipped(Box::new(ZlibDecoder::new(c.rest())), packing == 3),
            _ => Source::None,
        };
        let bytes = (width * usize::from(bits)).div_ceil(8);
        Self {
            source,
            bits,
            width,
            line: vec![0; bytes],
        }
    }

    /// Packed rows whose lengths are kept apart from them.
    pub fn packed(lengths: &'a [u8], rows: &'a [u8], bits: u16, width: usize, wide: bool) -> Self {
        let mut out = Self::of(Cursor::new(rows), 0, bits, width, 0, wide);
        out.source = Source::Packed(Cursor::new(lengths), Cursor::new(rows), wide);
        out
    }

    /// The next row. Damaged or missing data reads as 0.
    pub fn next(&mut self, out: &mut [f32]) {
        self.line.fill(0);
        match &mut self.source {
            Source::Plain(c) => {
                let n = self.line.len().min(c.left());
                if let Some(row) = c.take(n) {
                    self.line[..n].copy_from_slice(row);
                }
            }
            Source::Packed(lengths, rows, wide) => {
                let length = if *wide {
                    lengths.u32().map(|v| v as usize)
                } else {
                    lengths.u16().map(usize::from)
                };
                let length = length.unwrap_or(0).min(rows.left());
                if let Some(row) = rows.take(length) {
                    unpack(row, &mut self.line);
                }
            }
            Source::Zipped(from, differences) => {
                if from.read_exact(&mut self.line).is_err() {
                    self.source = Source::None;
                } else if *differences {
                    add_up(&mut self.line, self.bits, self.width);
                }
            }
            Source::None => {}
        }
        self.spread(out);
    }

    /// The row's bytes as numbers.
    fn spread(&self, out: &mut [f32]) {
        let line = &self.line;
        match self.bits {
            1 => {
                for (x, v) in out.iter_mut().enumerate() {
                    // A set bit is ink.
                    let ink = line.get(x / 8).is_some_and(|b| b & (0x80 >> (x % 8)) != 0);
                    *v = if ink { 0.0 } else { 1.0 };
                }
            }
            16 => {
                for (v, b) in out.iter_mut().zip(line.chunks_exact(2)) {
                    *v = f32::from(u16::from_be_bytes([b[0], b[1]])) / 65535.0;
                }
            }
            32 => {
                for (v, b) in out.iter_mut().zip(line.chunks_exact(4)) {
                    let read = f32::from_be_bytes([b[0], b[1], b[2], b[3]]);
                    *v = if read.is_finite() { read } else { 0.0 };
                }
            }
            _ => {
                for (v, b) in out.iter_mut().zip(line) {
                    *v = f32::from(*b) / 255.0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(data: &[u8], bits: u16, w: usize, h: usize) -> Vec<Vec<f32>> {
        let mut r = Rows::new(data, bits, w, h, false);
        (0..h)
            .map(|_| {
                let mut out = vec![0.0; w];
                r.next(&mut out);
                out
            })
            .collect()
    }

    #[test]
    fn packed_rows_unpack_and_damage_reads_as_zero() {
        // Two rows of four: a run of 255, then two single values and a cut.
        let data = [0, 1, 0, 2, 0, 3, 0xfd, 255, 1, 51, 102];
        let got = rows(&data, 8, 4, 2);
        assert_eq!(got[0], vec![1.0; 4]);
        assert_eq!(got[1], vec![0.2, 0.4, 0.0, 0.0]);
        assert_eq!(rows(&[0, 1, 9], 8, 3, 1)[0], vec![0.0; 3]);
        assert_eq!(rows(&[0, 9, 9], 8, 1, 1)[0], vec![0.0]);
    }

    #[test]
    fn sixteen_bit_zip_with_differences() {
        use std::io::Write;
        let mut z = flate2::write::ZlibEncoder::new(vec![0, 3], flate2::Compression::fast());
        // 1000, then 64535 more, which makes 65535.
        z.write_all(&[3, 232, 252, 23]).unwrap();
        let data = z.finish().unwrap();
        let got = rows(&data, 16, 2, 1);
        assert!((got[0][0] - 1000.0 / 65535.0).abs() < 1e-6);
        assert_eq!(got[0][1], 1.0);
    }

    #[test]
    fn bits_are_ink() {
        assert_eq!(rows(&[0, 0, 0b1010_0000], 1, 3, 1)[0], vec![0.0, 1.0, 0.0]);
    }
}
