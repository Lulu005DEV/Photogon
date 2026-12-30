//! Turns the settings ("descriptors") of a little-endian TIFF round.

use super::swap::{Turn, text};

/// A name: four letters, or any number led by their count.
fn id(t: &mut Turn) -> Option<()> {
    match t.u32()? {
        0 => t.code().map(drop),
        count => t.plain(count as usize),
    }
}

/// Settings without the version before them.
pub fn settings(t: &mut Turn) -> Option<()> {
    text(t)?;
    id(t)?;
    let count = t.u32()?;
    for _ in 0..count {
        id(t)?;
        value(t)?;
    }
    Some(())
}

fn reference(t: &mut Turn) -> Option<()> {
    let count = t.u32()?;
    for _ in 0..count {
        let kind = t.code()?;
        text(t)?;
        id(t)?;
        match &kind {
            b"prop" => id(t)?,
            b"Clss" => {}
            b"Enmr" => {
                id(t)?;
                id(t)?;
            }
            b"rele" | b"Idnt" | b"indx" => drop(t.u32()?),
            b"name" => text(t)?,
            _ => return None,
        }
    }
    Some(())
}

fn value(t: &mut Turn) -> Option<()> {
    match &t.code()? {
        b"obj " => reference(t),
        b"Objc" | b"GlbO" => settings(t),
        b"ObAr" => {
            t.u32()?;
            settings(t)
        }
        b"VlLs" => {
            let count = t.u32()?;
            (0..count).try_for_each(|_| value(t))
        }
        b"doub" => t.f64().map(drop),
        b"UntF" => {
            t.code()?;
            t.f64().map(drop)
        }
        b"UnFl" => {
            t.code()?;
            let count = t.u32()?;
            (0..count).try_for_each(|_| t.f64().map(drop))
        }
        b"TEXT" => text(t),
        b"enum" => {
            id(t)?;
            id(t)
        }
        b"long" => t.u32().map(drop),
        b"comp" => t.f64().map(drop),
        b"bool" => t.plain(1),
        b"type" | b"GlbC" => {
            text(t)?;
            id(t)
        }
        b"alis" | b"tdta" | b"Pth " => {
            let count = t.u32()?;
            t.plain(count as usize)
        }
        _ => None,
    }
}
