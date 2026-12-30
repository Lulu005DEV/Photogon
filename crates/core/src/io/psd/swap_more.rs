//! Turns adjustments, patterns and the files inside smart objects round.

use super::raw::Cursor;
use super::swap::{Turn, text};
use super::swap_desc as desc;

/// Short numbers to the end.
fn shorts(t: &mut Turn) -> Option<()> {
    while t.left() >= 2 {
        t.u16()?;
    }
    t.plain(t.left())
}

/// An adjustment by its key; `None` for one that is not known.
pub fn adjustment(key: &[u8; 4], t: &mut Turn) -> Option<()> {
    match key {
        b"hue2" => {
            t.u16()?;
            t.plain(2)?;
            shorts(t)
        }
        b"levl" => {
            for _ in 0..146.min(t.left() / 2) {
                t.u16()?;
            }
            if t.left() >= 4 {
                t.code()?;
            }
            shorts(t)
        }
        b"blnc" => {
            (0..9).try_for_each(|_| t.u16().map(drop))?;
            t.plain(t.left())
        }
        b"expA" => {
            t.u16()?;
            (0..3).try_for_each(|_| t.u32().map(drop))?;
            t.plain(t.left())
        }
        b"phfl" => {
            if t.u16()? == 3 {
                (0..3).try_for_each(|_| t.u32().map(drop))?;
            } else {
                (0..5).try_for_each(|_| t.u16().map(drop))?;
            }
            t.u32()?;
            t.plain(t.left())
        }
        b"curv" => {
            t.plain(1)?;
            t.u16()?;
            let channels = t.u32()?.count_ones();
            for _ in 0..channels {
                let points = t.u16()?;
                (0..points * 2).try_for_each(|_| t.u16().map(drop))?;
            }
            if t.left() >= 4 {
                t.code()?;
                shorts(t)?;
            }
            Some(())
        }
        _ => None,
    }
}

fn pascal(t: &mut Turn) -> Option<()> {
    let long = usize::from(*t.from.rest().first()?);
    t.plain(long + 1)
}

/// The files inside smart objects. What comes after a file's data (when it was
/// changed and by whom) is left out, so each says it is of the version that
/// had none of it.
pub fn files(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = super::write::Out::default();
    let mut c = Cursor::new(data);
    while c.left() >= 8 {
        let long = u64::from_le_bytes(c.take(8)?.try_into().ok()?) as usize;
        let own = c.take(long.min(c.left()))?;
        let _ = c.skip((long.next_multiple_of(4) - long).min(c.left()));
        let mut t = Turn::new(own);
        t.code()?;
        t.u32()?;
        let at = t.to.bytes.len();
        t.to.bytes[at - 4..].copy_from_slice(&2u32.to_be_bytes());
        pascal(&mut t)?;
        text(&mut t)?;
        t.code()?;
        t.code()?;
        let size = t.u64()? as usize;
        let settings = *t.from.rest().first()?;
        t.plain(1)?;
        if settings != 0 {
            t.u32()?;
            desc::settings(&mut t)?;
        }
        t.plain(size.min(t.left()))?;
        out.section(true, 4, |o| o.put(&t.to.bytes));
    }
    Some(out.bytes)
}

/// One plane of a pattern.
fn plane(t: &mut Turn) -> Option<()> {
    if t.u32()? == 0 {
        return Some(());
    }
    let long = t.u32()? as usize;
    if long == 0 {
        return Some(());
    }
    let end = t.left().checked_sub(long)?;
    let depth = t.u32()?;
    let (top, _, bottom, _) = (t.u32()?, t.u32()?, t.u32()?, t.u32()?);
    t.u16()?;
    let packed = *t.from.rest().first()?;
    t.plain(1)?;
    if packed == 1 {
        (top..bottom).try_for_each(|_| t.u16().map(drop))?;
    } else if depth == 16 {
        while t.left() >= end + 2 {
            t.u16()?;
        }
    }
    t.plain(t.left().checked_sub(end)?)
}

pub fn patterns(data: &[u8]) -> Option<Vec<u8>> {
    let mut t = Turn::new(data);
    while t.left() > 8 {
        let long = t.u32()? as usize;
        let end = t.left().checked_sub(long)?;
        t.u32()?;
        let mode = t.u32()?;
        t.u16()?;
        t.u16()?;
        text(&mut t)?;
        pascal(&mut t)?;
        if mode == 2 {
            t.plain(772)?;
        }
        t.u32()?;
        t.u32()?;
        (0..4).try_for_each(|_| t.u32().map(drop))?;
        let planes = t.u32()? + 2;
        for _ in 0..planes {
            if t.left() > end {
                plane(&mut t)?;
            }
        }
        t.plain(t.left().checked_sub(end)?)?;
        t.plain((long.next_multiple_of(4) - long).min(t.left()))?;
    }
    Some(t.to.bytes)
}
