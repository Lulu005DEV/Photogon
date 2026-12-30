//! The pattern tiles a PSD carries for its overlays, strokes and fills.

use std::collections::HashMap;

use super::raw::{Cursor, Raw, picture};
use crate::color::from_f32;
use crate::doc::Document;
use crate::fill::{MAX_PATTERN, Pattern};

/// Photogon's number for each of the file's patterns, by the file's name for
/// it.
pub type Patterns = HashMap<String, u32>;

/// Gives the document the file's patterns.
pub fn read(raw: &Raw, doc: &mut Document) -> Patterns {
    let mut out = Patterns::new();
    for (key, data) in &raw.blocks {
        if !matches!(key, b"Patt" | b"Pat2" | b"Pat3") {
            continue;
        }
        for (id, p) in tiles(data) {
            if let Some(number) = doc.define_pattern(&p.name, p.w, p.h, p.pixels.to_vec()) {
                out.insert(id, number);
            }
        }
    }
    out
}

/// Every tile in a block of them, with the file's name for it.
pub fn tiles(data: &[u8]) -> Vec<(String, Pattern)> {
    let mut out = Vec::new();
    let mut c = Cursor::new(data);
    while let Some(length) = c.u32() {
        let Some(own) = c.take((length as usize).min(c.left())) else {
            break;
        };
        // Padded to four bytes.
        let _ = c.skip(((4 - length as usize % 4) % 4).min(c.left()));
        if let Some((id, name, w, h, pixels)) = tile(&mut Cursor::new(own)) {
            out.extend(Pattern::new(0, &name, w, h, pixels).map(|p| (id, p)));
        }
    }
    out
}

type Tile = (String, String, u32, u32, Vec<[u8; 4]>);

/// The tile a pattern file has next.
pub fn next(c: &mut Cursor) -> Option<(String, Pattern)> {
    let (id, name, w, h, pixels) = tile(c)?;
    Some((id, Pattern::new(0, &name, w, h, pixels)?))
}

fn tile(c: &mut Cursor) -> Option<Tile> {
    let _version = c.u32()?;
    let mode = c.u32()? as u16;
    let _size = (c.u16()?, c.u16()?);
    let name = c.unicode()?;
    let id = c.pascal(1)?;
    let table = if mode == super::raw::INDEXED {
        let colors = c.take(768)?;
        c.skip(4)?;
        // Stored colour by colour; the file's own table is channel by channel.
        (0..3)
            .flat_map(|k| (0..256).map(move |i| colors[i * 3 + k]))
            .collect()
    } else {
        Vec::new()
    };
    let _version = c.u32()?;
    let mut list = c.section(false)?;
    let rect = [list.i32()?, list.i32()?, list.i32()?, list.i32()?];
    let area = picture::area(rect);
    let most = MAX_PATTERN as i32;
    if area.is_empty() || area.w > most || area.h > most {
        return None;
    }
    let count = list.u32()? as usize;
    let (w, h) = (area.w as usize, area.h as usize);
    let mut channels: Vec<(usize, Vec<f32>)> = Vec::new();
    // Colours first, then a place for a user mask and one for transparency.
    for i in 0..count.min(64) + 2 {
        let Some(written) = list.u32() else { break };
        if written == 0 {
            continue;
        }
        let Some(mut own) = list.section(false) else {
            break;
        };
        if own.left() == 0 {
            continue;
        }
        let bits = own.u32()? as u16;
        let rect = picture::area([own.i32()?, own.i32()?, own.i32()?, own.i32()?]);
        own.skip(2)?;
        let packing = u16::from(own.u8()?);
        if (rect.w, rect.h) == (area.w, area.h) {
            channels.push((i, picture::plane(own, packing, bits, w, h)));
        }
    }
    let clear = channels
        .iter()
        .position(|c| c.0 > count)
        .map(|i| channels.remove(i).1);
    channels.retain(|c| c.0 < count);
    let planes: Vec<Vec<f32>> = channels.into_iter().map(|c| c.1).collect();
    let mut px: Vec<[f32; 4]> = match clear {
        Some(a) => a.iter().map(|a| [0.0, 0.0, 0.0, *a]).collect(),
        None => vec![[0.0, 0.0, 0.0, 1.0]; w * h],
    };
    super::raw::color::Reading::for_mode(mode, &table).colors(&planes, &mut px);
    let pixels = px.into_iter().map(from_f32).collect();
    Some((id, name, w as u32, h as u32, pixels))
}
