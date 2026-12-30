//! Settings of Curves and Levels in files of their own.

use crate::adjust::{CurvesSet, LevelsSet, straight_curves};
use crate::io::psd::presets::Cursor;

/// The curves of a `.acv` file: all colors, then each channel.
pub fn curves(bytes: &[u8]) -> Result<CurvesSet, String> {
    read_curves(bytes).ok_or_else(|| "That is no Curves file.".to_owned())
}

fn read_curves(bytes: &[u8]) -> Option<CurvesSet> {
    let mut c = Cursor::new(bytes);
    let version = c.u16()?;
    if !matches!(version, 1 | 4) {
        return None;
    }
    let count = c.u16()?;
    // Version 1 has a bit for each curve that is there.
    let there = |i: u16| match version {
        1 => count & 1 << i != 0,
        _ => i < count,
    };
    let mut out = straight_curves();
    for i in (0..16).filter(|i| there(*i)) {
        let points = c.u16()?;
        if !(2..=19).contains(&points) {
            return None;
        }
        let mut own = Vec::new();
        for _ in 0..points {
            // What comes out stands first.
            let (after, before) = (c.u16()?, c.u16()?);
            own.push((before.min(255) as u8, after.min(255) as u8));
        }
        own.sort_by_key(|p| p.0);
        own.dedup_by_key(|p| p.0);
        if let Some(slot) = out.get_mut(usize::from(i)).filter(|_| own.len() > 1) {
            *slot = own;
        }
    }
    Some(out)
}

/// The settings of a `.alv` file.
pub fn levels(bytes: &[u8]) -> Result<LevelsSet, String> {
    read_levels(bytes).ok_or_else(|| "That is no Levels file.".to_owned())
}

fn read_levels(bytes: &[u8]) -> Option<LevelsSet> {
    let mut c = Cursor::new(bytes);
    if c.u16()? != 2 {
        return None;
    }
    let mut out = LevelsSet::default();
    for slot in &mut out {
        let mut next = || c.u16();
        let byte = |v: u16| v.min(255) as u8;
        slot.black = byte(next()?);
        slot.white = byte(next()?);
        slot.out_black = byte(next()?);
        slot.out_white = byte(next()?);
        slot.gamma = f32::from(next()?).clamp(10.0, 999.0) / 100.0;
    }
    Some(out)
}
