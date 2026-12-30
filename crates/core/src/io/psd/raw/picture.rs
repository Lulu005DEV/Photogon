//! Pixels: a layer's, a mask's and the flattened picture's, unpacked in bands
//! so that a big file needs little memory on the way in.

use rayon::prelude::*;

use super::channel::Rows;
use super::color::Reading;
use super::{Cursor, MaskData, Raw, RawLayer};
use crate::depth::Depth;
use crate::geom::IRect;
use crate::tile::{Make, Pixels, Plane, Store, TILE};

/// Rows unpacked at a time.
const BAND: i32 = TILE;

/// The depth Photogon keeps a file's pixels at.
pub fn depth(raw: &Raw) -> Depth {
    match raw.bits {
        16 => Depth::Sixteen,
        32 => Depth::Float,
        _ => Depth::Eight,
    }
}

/// How a file's layers are stored here.
pub fn store(raw: &Raw) -> Store {
    let make = match raw.mode {
        super::CMYK => Make::Inks,
        super::MULTICHANNEL => Make::Sheet,
        _ => Make::Colors,
    };
    Store {
        depth: depth(raw),
        make,
    }
}

pub fn area([top, left, bottom, right]: [i32; 4]) -> IRect {
    let (w, h) = (right.saturating_sub(left), bottom.saturating_sub(top));
    if w <= 0 || h <= 0 {
        IRect::new(left, top, 0, 0)
    } else {
        IRect::new(left, top, w, h)
    }
}

/// Fills `rect` of `pixels` (at the document's depth) from rows of colour
/// channels and one of transparency.
fn fill(
    reading: &Reading,
    rect: IRect,
    mut colors: Vec<Rows>,
    mut alpha: Option<Rows>,
    pixels: &mut Pixels,
) {
    let width = rect.w as usize;
    let mut top = rect.y;
    while top < rect.bottom() {
        let rows = BAND.min(rect.bottom() - top) as usize;
        let band = |from: &mut Rows| {
            let mut out = vec![0.0f32; width * rows];
            out.chunks_exact_mut(width).for_each(|row| from.next(row));
            out
        };
        let planes: Vec<Vec<f32>> = colors.par_iter_mut().map(band).collect();
        let clear = alpha.as_mut().map(band);
        let px = reading.whole(&planes, clear.as_deref(), width * rows);
        pixels.write_inks(IRect::new(rect.x, top, rect.w, rows as i32), &px);
        top += BAND;
    }
}

/// A layer's own pixels, in canvas coordinates.
pub fn layer(raw: &Raw, reading: &Reading, layer: &RawLayer) -> Pixels {
    let mut pixels = Pixels::new(store(raw));
    let rect = area(layer.rect);
    if rect.is_empty() || is_damaged(raw, layer) {
        return pixels;
    }
    let (w, h) = (rect.w as usize, rect.h as usize);
    let rows = |data| Rows::new(data, raw.bits, w, h, raw.wide);
    let colors: Vec<Rows> = (0..raw.inks() as i16)
        .filter_map(|c| layer.channel(c))
        .map(rows)
        .collect();
    if colors.is_empty() {
        return pixels;
    }
    let alpha = layer.channel(-1).map(rows);
    fill(reading, rect, colors, alpha, &mut pixels);
    pixels.prune();
    pixels
}

/// False for a rectangle no real file has, only a damaged or hostile one: too
/// large for a picture, or for the `held` bytes that are to fill it.
pub(super) fn sane(rect: IRect, bits: u16, held: usize) -> bool {
    const MOST: i32 = 300_000;
    let size = rect.w <= MOST && rect.h <= MOST;
    let place = rect.x.saturating_abs() <= MOST * 4 && rect.y.saturating_abs() <= MOST * 4;
    size && place && super::can_hold(rect.w as u64 * rect.h as u64, bits, held)
}

/// Whether a layer's rectangle cannot be right.
pub fn is_damaged(raw: &Raw, layer: &RawLayer) -> bool {
    let rect = area(layer.rect);
    let held = layer.channels.iter().map(|c| c.1.len()).sum();
    !rect.is_empty() && !sane(rect, raw.bits, held)
}

/// A mask in canvas coordinates. `at` is where its layer lies.
pub fn mask(raw: &Raw, data: &[u8], mask: &MaskData, at: (i32, i32)) -> Plane<u8> {
    let mut plane = Plane::new(mask.outside);
    let mut rect = area(mask.rect);
    if mask.relative() {
        rect = rect.translate(at.0, at.1);
    }
    if !rect.is_empty() && sane(rect, raw.bits, data.len()) {
        let mut rows = Rows::new(data, raw.bits, rect.w as usize, rect.h as usize, raw.wide);
        gray(&mut rows, rect, &mut plane);
    }
    plane
}

pub(super) fn gray(rows: &mut Rows, rect: IRect, plane: &mut Plane<u8>) {
    let width = rect.w as usize;
    let mut top = rect.y;
    while top < rect.bottom() {
        let count = BAND.min(rect.bottom() - top);
        let mut line = vec![0.0f32; width];
        let mut out = Vec::with_capacity(width * count as usize);
        for _ in 0..count {
            rows.next(&mut line);
            out.extend(line.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
        }
        plane.write_rect(IRect::new(rect.x, top, rect.w, count), &out);
        top += BAND;
    }
    plane.prune();
}

/// The flattened picture's channels as separate rows to read.
fn merged<'a>(raw: &Raw<'a>) -> Option<Vec<Rows<'a>>> {
    let mut c = Cursor::new(raw.merged);
    let packing = c.u16()?;
    let (w, h) = (raw.width as usize, raw.height as usize);
    let row = (w * usize::from(raw.bits)).div_ceil(8);
    let entry = if raw.wide { 4 } else { 2 };
    let mut out = Vec::new();
    match packing {
        0 => {
            for _ in 0..raw.channels {
                let data = c.take((row * h).min(c.left()))?;
                out.push(Rows::of(Cursor::new(data), 0, raw.bits, w, h, raw.wide));
            }
        }
        1 => {
            // The lengths of every row of every channel come first.
            let mut tables = Vec::new();
            for _ in 0..raw.channels {
                tables.push(c.take(h * entry)?);
            }
            for table in tables {
                let sizes = table.chunks_exact(entry);
                let size = |b: &[u8]| b.iter().fold(0usize, |n, v| (n << 8) | usize::from(*v));
                let total: usize = sizes.map(size).sum();
                let data = c.take(total.min(c.left()))?;
                out.push(Rows::packed(table, data, raw.bits, w, raw.wide));
            }
        }
        2 | 3 => {
            // One stream for all channels: unpacked whole, then cut up.
            return None;
        }
        _ => return None,
    }
    Some(out)
}

/// The flattened picture. False if the file has none that can be read.
pub fn flat(raw: &Raw, reading: &Reading, pixels: &mut Pixels) -> bool {
    let rect = IRect::new(0, 0, raw.width as i32, raw.height as i32);
    let Some(mut rows) = merged(raw) else {
        return false;
    };
    let mut extra = rows.split_off(raw.inks().min(rows.len()));
    let alpha = (raw.clear && !extra.is_empty()).then(|| extra.remove(0));
    if rows.is_empty() {
        return false;
    }
    fill(reading, rect, rows, alpha, pixels);
    true
}

/// Each channel of a Multichannel file as a picture of its own.
pub fn sheets(raw: &Raw) -> Vec<Pixels> {
    let rect = IRect::new(0, 0, raw.width as i32, raw.height as i32);
    let rows = merged(raw).unwrap_or_default();
    rows.into_iter()
        .map(|rows| {
            let mut pixels = Pixels::new(store(raw));
            fill(&Reading::Gray, rect, vec![rows], None, &mut pixels);
            pixels
        })
        .collect()
}

/// The channels beyond the picture's own colours and transparency.
pub fn extra(raw: &Raw) -> Vec<Plane<u8>> {
    let rect = IRect::new(0, 0, raw.width as i32, raw.height as i32);
    let skip = raw.inks() + usize::from(raw.clear);
    if raw.channels <= skip {
        return Vec::new();
    }
    let rows = merged(raw).unwrap_or_default();
    rows.into_iter()
        .skip(skip)
        .map(|mut rows| {
            let mut plane = Plane::new(0);
            gray(&mut rows, rect, &mut plane);
            plane
        })
        .collect()
}

/// A whole channel at once, for pictures known to be small.
pub fn plane(from: Cursor, packing: u16, bits: u16, w: usize, h: usize) -> Vec<f32> {
    let mut rows = Rows::of(from, packing, bits, w, h, false);
    let mut out = vec![0.0; w * h];
    out.chunks_exact_mut(w).for_each(|row| rows.next(row));
    out
}
