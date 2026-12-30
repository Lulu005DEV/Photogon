//! The samples of a TIFF, taken out of its strips and tiles.

use tiff::decoder::DecodingResult;

use super::Reader;
use super::facts::Facts;

/// Files that claim to be larger than their data could ever unpack to are
/// left alone.
const TIGHTEST: u64 = 1200;

/// All samples, channel after channel, the higher byte first.
pub fn planes(d: &mut Reader, f: &Facts, bytes: usize) -> Option<Vec<u8>> {
    let (w, h) = (f.width as usize, f.height as usize);
    let size = (w * h) as u64 * (f.samples * f.wide) as u64;
    if size > bytes as u64 * TIGHTEST {
        return None;
    }
    let mut out = vec![0u8; size as usize];
    let (cw, ch) = d.chunk_dimensions();
    let (cw, ch) = (cw.max(1) as usize, ch.max(1) as usize);
    let across = w.div_ceil(cw);
    let each = across * h.div_ceil(ch);
    let (sets, step) = if f.planar {
        (f.samples, 1)
    } else {
        (1, f.samples)
    };
    for set in 0..sets {
        for n in 0..each {
            let data = d.read_chunk((set * each + n) as u32).ok()?;
            let (x, y) = ((n % across) * cw, (n / across) * ch);
            let (dw, dh) = (cw.min(w - x), ch.min(h - y));
            let row = match &data {
                DecodingResult::U8(v) => v.len(),
                DecodingResult::U16(v) => v.len(),
                _ => return None,
            } / dh.max(1);
            if row < dw * step {
                return None;
            }
            for (k, line) in (0..step).flat_map(|k| (0..dh).map(move |line| (k, line))) {
                let to = ((set + k) * w * h + (y + line) * w + x) * f.wide;
                let to = &mut out[to..to + dw * f.wide];
                let from = (0..dw).map(|i| line * row + i * step + k);
                match &data {
                    DecodingResult::U8(v) => to.iter_mut().zip(from).for_each(|(t, i)| *t = v[i]),
                    DecodingResult::U16(v) => to
                        .chunks_exact_mut(2)
                        .zip(from)
                        .for_each(|(t, i)| t.copy_from_slice(&v[i].to_be_bytes())),
                    _ => return None,
                }
            }
        }
    }
    Some(out)
}

/// From TIFF's way of writing colors to that of a PSD.
pub fn turn(f: &Facts, data: &mut [u8]) {
    let plane = data.len() / f.samples;
    match f.kind {
        0 | 5 => data[..plane * f.own()].iter_mut().for_each(|v| *v = !*v),
        // Their zero is in the middle there.
        8 => data[plane..plane * 3]
            .chunks_exact_mut(f.wide)
            .for_each(|v| v[0] ^= 0x80),
        9 if f.wide == 2 => data[..plane].chunks_exact_mut(2).for_each(|v| {
            let l = u32::from(u16::from_be_bytes([v[0], v[1]])) * 65_535 / 65_280;
            v.copy_from_slice(&(l.min(65_535) as u16).to_be_bytes());
        }),
        _ => {}
    }
}
