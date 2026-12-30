//! Turns the layer records of a little-endian TIFF round, and their pixels.

use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;

use super::swap::{Turn, blocks};

/// A channel: its number, how long it is and how many rows it has.
struct Channel {
    long: usize,
    rows: usize,
}

/// A rectangle; gives its height.
fn rect(t: &mut Turn) -> Option<usize> {
    let mut side = || t.u32().map(|v| i64::from(v as i32));
    let (top, _, bottom, _) = (side()?, side()?, side()?, side()?);
    Some((bottom - top).max(0) as usize)
}

/// The mask's settings. Gives the rows of the mask and of the layer's own
/// mask, when both are there.
fn mask(t: &mut Turn) -> Option<(usize, usize)> {
    let long = t.u32()? as usize;
    if long == 0 {
        return Some((0, 0));
    }
    let end = t.left().checked_sub(long)?;
    let rows = rect(t)?;
    t.plain(1)?;
    let flags = *t.from.rest().first()?;
    t.plain(1)?;
    if flags & 16 != 0 {
        let which = *t.from.rest().first()?;
        t.plain(1)?;
        for bit in 0..4 {
            match (which >> bit & 1, bit % 2) {
                (0, _) => {}
                (_, 0) => t.plain(1)?,
                _ => drop(t.f64()?),
            }
        }
    }
    let mut own = rows;
    if t.left() - end >= 18 {
        t.plain(2)?;
        own = rect(t)?;
    }
    t.plain(t.left().checked_sub(end)?)?;
    Some((rows, own))
}

/// The "Blend If" sliders, four bytes each: the dark two, then the light two.
/// Some programs turn those round and some do not, but their order tells.
fn range_bytes(t: &mut Turn, long: usize) -> Option<()> {
    let bytes = t.from.take(long)?;
    let rises = |b: &[u8; 4]| b.is_sorted();
    let (all, rest) = bytes.as_chunks::<4>();
    let back = !all.iter().all(rises);
    for own in all {
        let mut own = *own;
        if back {
            own.reverse();
        }
        t.to.put(&own);
    }
    t.to.put(rest);
    Some(())
}

fn record(t: &mut Turn, out: &mut Vec<Channel>) -> Option<()> {
    let rows = rect(t)?;
    let count = t.u16()?;
    let mut own = Vec::new();
    for _ in 0..count {
        let id = t.u16()? as i16;
        own.push((id, t.u32()? as usize));
    }
    t.code()?;
    t.code()?;
    t.plain(4)?;
    let extra = t.u32()? as usize;
    // The blocks can change their length, so the length is put down later.
    let at = t.to.bytes.len();
    let end = t.left().checked_sub(extra)?;
    let (masked, real) = mask(t)?;
    let ranges = t.u32()? as usize;
    range_bytes(t, ranges)?;
    let name = usize::from(*t.from.rest().first()?) + 1;
    t.plain(name.next_multiple_of(4))?;
    let rest = t.from.take(t.left().checked_sub(end)?)?;
    t.to.put(&blocks(rest, 2));
    let long = (t.to.bytes.len() - at) as u32;
    t.to.bytes[at - 4..at].copy_from_slice(&long.to_be_bytes());
    out.extend(own.into_iter().map(|(id, long)| Channel {
        long,
        rows: match id {
            -2 => masked,
            -3 => real,
            _ => rows,
        },
    }));
    Some(())
}

/// Every group of `N` bytes the other way round.
fn turned(bytes: &mut [u8], size: usize) {
    bytes.chunks_exact_mut(size).for_each(<[u8]>::reverse);
}

/// One channel, `wide` bytes to a number.
fn channel(t: &mut Turn, own: &Channel, wide: usize) -> Option<()> {
    let body = own.long.checked_sub(2)?;
    let kind = t.u16()?;
    let mut data = t.from.take(body)?.to_vec();
    match kind {
        0 => turned(&mut data, wide),
        1 => turned(data.get_mut(..own.rows * 2)?, 2),
        // At 32 bits the bytes of the numbers are kept apart already.
        2 | 3 if wide == 2 || (kind == 2 && wide == 4) => {
            let mut open = Vec::new();
            ZlibDecoder::new(&data[..]).read_to_end(&mut open).ok()?;
            turned(&mut open, wide);
            let mut shut = ZlibEncoder::new(Vec::new(), Compression::fast());
            shut.write_all(&open).ok()?;
            data = shut.finish().ok()?;
        }
        _ => {}
    }
    t.to.put(&data);
    Some(())
}

/// The whole list of layers. A channel that is packed anew has another length,
/// which its record is told.
pub fn layers(data: &[u8], wide: usize) -> Option<Vec<u8>> {
    let mut t = Turn::new(data);
    let count = i32::from(t.u16()? as i16).unsigned_abs();
    let mut all = Vec::new();
    for _ in 0..count {
        record(&mut t, &mut all)?;
    }
    let mut at = all.iter();
    let places = lengths(&t.to.bytes)?;
    for place in places {
        let from = t.to.bytes.len();
        channel(&mut t, at.next()?, wide)?;
        let long = (t.to.bytes.len() - from) as u32;
        t.to.bytes[place..place + 4].copy_from_slice(&long.to_be_bytes());
    }
    t.to.pad(0, 2);
    Some(t.to.bytes)
}

/// Where the records, already turned, say how long each channel is.
fn lengths(records: &[u8]) -> Option<Vec<usize>> {
    let u16_at = |at: usize| {
        Some(u16::from_be_bytes([
            *records.get(at)?,
            *records.get(at + 1)?,
        ]))
    };
    let mut out = Vec::new();
    let mut at = 2;
    while at < records.len() {
        let count = usize::from(u16_at(at + 16)?);
        out.extend((0..count).map(|i| at + 20 + i * 6));
        let extra = at + 18 + count * 6 + 12;
        let long = records.get(extra..extra + 4)?;
        at = extra + 4 + u32::from_be_bytes(long.try_into().ok()?) as usize;
    }
    Some(out)
}
