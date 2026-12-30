//! Notes stuck on the picture, which a PSD calls annotations.

use super::raw::Cursor;
use super::write::Out;
use crate::doc::Note;

pub const KEY: [u8; 4] = *b"Anno";

/// How large Photoshop's sign for a note is.
const SIGN: i32 = 20;
/// The window a note opens in.
const WINDOW: (i32, i32) = (240, 140);

fn words(data: &[u8]) -> String {
    let text = match data.strip_prefix(b"\xfe\xff") {
        Some(wide) => {
            let (pairs, _) = wide.as_chunks::<2>();
            let units: Vec<u16> = pairs.iter().map(|p| u16::from_be_bytes(*p)).collect();
            String::from_utf16_lossy(&units)
        }
        None => data.iter().map(|b| char::from(*b)).collect(),
    };
    text.trim_end_matches('\r').replace('\r', "\n")
}

/// One note: where it is and what it says. `None` for a sound.
fn one(mut c: Cursor<'_>) -> Option<((i32, i32), String)> {
    if &c.tag()? != b"txtA" {
        return None;
    }
    c.skip(4)?;
    let (top, left) = (c.i32()?, c.i32()?);
    c.skip(8 + 16 + 10)?;
    c.pascal(2)?; // who wrote it
    c.pascal(2)?; // and when
    c.skip(8)?;
    let long = c.u32()? as usize;
    Some(((left, top), words(c.take(long.min(c.left()))?)))
}

pub fn read(block: &[u8]) -> Vec<((i32, i32), String)> {
    let mut c = Cursor::new(block);
    let mut out = Vec::new();
    if c.skip(8).is_none() {
        return out;
    }
    while let Some(long) = c.u32() {
        let Some(own) = (long as usize).checked_sub(4).and_then(|n| c.take(n)) else {
            break;
        };
        out.extend(one(Cursor::new(own)));
    }
    out
}

/// The block for `notes`: the file's old one while they are the same.
pub fn write(notes: &[Note], old: Option<&[u8]>) -> Vec<u8> {
    let same = |old: &&[u8]| {
        let was = read(old);
        was.len() == notes.len()
            && was
                .iter()
                .zip(notes)
                .all(|(w, n)| w.0 == n.at && w.1 == n.text)
    };
    if let Some(old) = old.filter(same) {
        return old.to_vec();
    }
    let mut out = Out::default();
    out.u16(2);
    out.u16(1);
    out.u32(notes.len() as u32);
    for note in notes {
        let mut own = Out::default();
        own.put(b"txtA");
        own.u8(0);
        own.u8(0x1c);
        own.u16(1);
        let (x, y) = note.at;
        [y, x, y + SIGN, x + SIGN].iter().for_each(|v| own.i32(*v));
        [y, x, y + WINDOW.1, x + WINDOW.0]
            .iter()
            .for_each(|v| own.i32(*v));
        // A light yellow, in RGB.
        [0, 0xffff, 0xffff, 0x8381, 0]
            .iter()
            .for_each(|v| own.u16(*v));
        own.pascal("", 2);
        own.pascal("", 2);
        let units = note.text.replace('\n', "\r");
        let units: Vec<u8> = units.encode_utf16().flat_map(u16::to_be_bytes).collect();
        own.u32(units.len() as u32 + 14);
        own.put(b"txtC");
        own.u32(units.len() as u32 + 2);
        own.put(b"\xfe\xff");
        own.put(&units);
        own.pad(0, 4);
        out.u32(own.bytes.len() as u32 + 4);
        out.put(&own.bytes);
    }
    out.bytes
}
