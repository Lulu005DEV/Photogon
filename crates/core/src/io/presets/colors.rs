//! Swatch files: Photoshop's own (.aco), those all of Adobe's programs share
//! (.ase) and color tables (.act).

use super::gradients::plain;
use crate::color::{Rgba8, from_f32, to_hex};
use crate::fill::swatches::Swatch;
use crate::io::psd::presets::{Cursor, from_lab, numbered, printed};

fn swatch(name: &str, color: Rgba8) -> Swatch {
    let name = plain(name);
    Swatch {
        name: if name == "Untitled" {
            to_hex(color)
        } else {
            name
        },
        color,
    }
}

/// The colors stand there twice: first without names, for old versions.
pub fn aco(bytes: &[u8]) -> Result<Vec<Swatch>, String> {
    let mut c = Cursor::new(bytes);
    let mut out = Vec::new();
    while let Some(version @ (1 | 2)) = c.u16() {
        let count = c.u16().unwrap_or(0);
        let mut list = Vec::new();
        for _ in 0..count {
            let Some(next) = color(&mut c, version == 2) else {
                break;
            };
            list.push(next);
        }
        if list.len() >= out.len() {
            out = list;
        }
    }
    if out.is_empty() {
        return Err("That is no swatch file.".into());
    }
    Ok(out)
}

fn color(c: &mut Cursor, named: bool) -> Option<Swatch> {
    let space = c.u16()?;
    let values = [c.u16()?, c.u16()?, c.u16()?, c.u16()?];
    let name = if named { c.unicode()? } else { String::new() };
    Some(swatch(&name, numbered(space, values)))
}

pub fn ase(bytes: &[u8]) -> Result<Vec<Swatch>, String> {
    let mut c = Cursor::new(bytes);
    if c.tag() != Some(*b"ASEF") || c.u16() != Some(1) {
        return Err("That is no swatch exchange file.".into());
    }
    let _minor = c.u16();
    let _blocks = c.u32();
    let mut out = Vec::new();
    while let (Some(kind), Some(length)) = (c.u16(), c.u32()) {
        let Some(own) = c.take((length as usize).min(c.left())) else {
            break;
        };
        // The others open and close groups.
        if kind == 1 {
            out.extend(shared(Cursor::new(own)));
        }
    }
    Ok(out)
}

fn shared(mut c: Cursor) -> Option<Swatch> {
    let letters = c.u16()?;
    let units: Option<Vec<u16>> = (0..letters).map(|_| c.u16()).collect();
    let name = String::from_utf16_lossy(&units?);
    let kind = c.tag()?;
    let mut value = || c.u32().map(f32::from_bits).filter(|v| v.is_finite());
    let [r, g, b] = match &kind {
        b"RGB " => [value()?, value()?, value()?],
        b"CMYK" => printed([value()?, value()?, value()?, value()?]),
        b"LAB " => {
            // Lightness from 0 to 1, though some programs write percent.
            let (l, a, b) = (value()?, value()?, value()?);
            from_lab([if l <= 1.0 { l * 100.0 } else { l }, a, b])
        }
        b"Gray" => [value()?; 3],
        _ => return None,
    };
    Some(swatch(&name, from_f32([r, g, b, 1.0])))
}

/// 256 colors of three bytes, and perhaps how many of them count.
pub fn act(bytes: &[u8]) -> Result<Vec<Swatch>, String> {
    if bytes.len() != 768 && bytes.len() != 772 {
        return Err("That is no color table.".into());
    }
    let used = bytes.get(768..770).map_or(256, |n| {
        usize::from(u16::from_be_bytes([n[0], n[1]])).clamp(1, 256)
    });
    let each = bytes[..768].chunks_exact(3).take(used);
    Ok(each.map(|c| swatch("", [c[0], c[1], c[2], 255])).collect())
}
