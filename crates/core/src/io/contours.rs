//! Contour files (`.shc`), as Adobe's published file format document has
//! them: a list of named contours.

use super::psd::for_brushes::Out;
use crate::doc::Contour;

pub type Named = (String, Contour);

const MARK: &[u8; 4] = b"8BFS";

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn text(&mut self) -> Option<String> {
        let count = self.u32()? as usize;
        let bytes = self.take(count.checked_mul(2)?)?;
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|b| u16::from_be_bytes([b[0], b[1]]))
            .collect();
        let text = String::from_utf16_lossy(&units);
        Some(text.trim_end_matches('\0').to_owned())
    }
}

/// Every contour of the file that can be read; `None` when it is no such
/// file.
pub fn read(bytes: &[u8]) -> Option<Vec<Named>> {
    let mut r = Reader(bytes);
    if r.take(4)? != MARK || r.u16()? != 1 {
        return None;
    }
    let count = r.u32()?;
    let mut all = Vec::new();
    for _ in 0..count.min(10_000) {
        let Some(one) = contour(&mut r) else { break };
        all.push(one);
    }
    Some(all)
}

fn contour(r: &mut Reader) -> Option<Named> {
    let version = r.u32()?;
    let name = r.text()?;
    let count = usize::from(r.u16()?);
    let share = |v: u16| f32::from(v.min(255)) / 255.0;
    let mut points = Vec::with_capacity(count);
    for _ in 0..count {
        let (output, input) = (r.u16()?, r.u16()?);
        points.push((share(input), share(output)));
    }
    // The first version does not say which points are smooth: all of them.
    let smooth: Vec<bool> = if version >= 2 {
        r.take(count)?.iter().map(|b| *b != 0).collect()
    } else {
        vec![true; count]
    };
    // The range of the input that counts, which Photogon always uses whole.
    r.take(8)?;
    let mut both: Vec<_> = points.into_iter().zip(smooth).collect();
    both.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
    let (points, smooth): (Vec<_>, Vec<_>) = both.into_iter().unzip();
    (points.len() >= 2).then_some((name, Contour { points, smooth }))
}

pub fn write(all: &[Named]) -> Vec<u8> {
    let mut out = Out::default();
    out.put(MARK);
    out.u16(1);
    out.u32(all.len() as u32);
    for (name, c) in all {
        out.u32(2);
        out.unicode(name);
        out.u16(c.points.len() as u16);
        let whole = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u16;
        for (input, output) in &c.points {
            out.u16(whole(*output));
            out.u16(whole(*input));
        }
        (0..c.points.len()).for_each(|i| out.u8(u8::from(c.is_smooth(i))));
        out.u32(0);
        out.u32(255);
    }
    out.bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contours_go_out_and_come_back() {
        let mut round = Contour::preset(1);
        round.set_smooth(1, true);
        let all = vec![
            ("Zigzag".to_owned(), Contour::preset(8)),
            ("Round · cone".to_owned(), round),
        ];
        let back = read(&write(&all)).unwrap_or_default();
        assert_eq!(back.len(), 2);
        assert_eq!(back[1].0, "Round · cone");
        assert_eq!(back[1].1.smooth, [false, true, false]);
        for (a, b) in all.iter().zip(&back) {
            for (p, q) in a.1.points.iter().zip(&b.1.points) {
                assert!((p.0 - q.0).abs() < 0.003 && (p.1 - q.1).abs() < 0.003);
            }
        }
    }

    #[test]
    fn other_files_and_broken_ones_do_no_harm() {
        assert!(read(b"nothing of the kind").is_none());
        let good = write(&[("A".to_owned(), Contour::preset(4))]);
        for n in 0..good.len() {
            let _ = read(&good[..n]);
        }
    }
}
