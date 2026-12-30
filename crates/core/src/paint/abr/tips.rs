//! The tips in a brush file: pictures, and discs that are only described.

use std::sync::Arc;

use super::reader::{Fail, Reader, unpack_rows};
use super::{AbrFile, Pictures, names, plain};
use crate::paint::BrushSettings;
use crate::paint::mask_image::{MAX_MASK, Mask};
use crate::paint::preset::BrushPreset;

/// A disc in an old file.
pub(super) fn computed(body: &mut Reader, name: String) -> Result<BrushPreset, Fail> {
    body.skip(4)?;
    let spacing = body.u16()?;
    let (size, roundness) = (body.u16()?, body.u16()?);
    let angle = body.u16()? as i16;
    let hardness = body.u16()?;
    let share = |v: u16| (f32::from(v) / 100.0).clamp(0.0, 1.0);
    if size == 0 {
        return Err("it has no size");
    }
    Ok(BrushPreset {
        name,
        folder: String::new(),
        settings: BrushSettings {
            size: f32::from(size),
            roundness: share(roundness).max(0.05),
            // The other way round is up.
            angle: -f32::from(angle),
            hardness: share(hardness),
            spacing: spaced(spacing),
            ..BrushSettings::default()
        },
        images: crate::paint::BrushImages::default(),
        mixing: None,
    })
}

/// Spacing in percent; none written means "as the hand moves".
fn spaced(percent: u16) -> f32 {
    if percent == 0 {
        0.25
    } else {
        (f32::from(percent) / 100.0).clamp(0.01, 10.0)
    }
}

pub(super) fn old_picture(
    body: &mut Reader,
    version: u16,
    own: String,
) -> Result<BrushPreset, Fail> {
    body.skip(4)?;
    let spacing = body.u16()?;
    let name = if version == 2 {
        names::readable(&body.name()?)
    } else {
        String::new()
    };
    body.skip(9)?;
    let mask = Arc::new(tip(body)?);
    let name = if name.is_empty() { own } else { name };
    Ok(plain(name, mask, spaced(spacing)))
}

/// The pictures of a new file. `order` gets their names one after another.
pub(super) fn samples(
    body: &[u8],
    sub: u16,
    file: &mut AbrFile,
    pictures: &mut Pictures,
    order: &mut Vec<String>,
) {
    let mut r = Reader::new(body);
    let mut n = 0;
    while !r.at_end() {
        let Ok(size) = r.u32() else { break };
        let padded = (size as usize).div_ceil(4).saturating_mul(4);
        let Ok(raw) = r.take(padded.min(r.left())) else {
            break;
        };
        n += 1;
        let mut b = Reader::new(raw);
        let read = b.pascal().and_then(|id| {
            b.skip(if sub == 1 { 10 } else { 264 })?;
            Ok((id, tip(&mut b)?))
        });
        match read {
            Ok((id, mask)) => {
                pictures.tips.insert(id.clone(), Arc::new(mask));
                order.push(id);
            }
            Err(why) => file.notes.push(format!("Brush {n} was skipped: {why}.")),
        }
    }
}

/// The bounds, depth and picture of one tip.
fn tip(r: &mut Reader) -> Result<Mask, Fail> {
    let (top, left, bottom, right) = (r.i32()?, r.i32()?, r.i32()?, r.i32()?);
    let depth = r.u16()?;
    let packed = r.u8()? != 0;
    let (w, h) = (
        i64::from(right) - i64::from(left),
        i64::from(bottom) - i64::from(top),
    );
    if w <= 0 || h <= 0 || w > i64::from(MAX_MASK) || h > i64::from(MAX_MASK) {
        return Err("its size is not usable");
    }
    let step = match depth {
        8 => 1,
        16 => 2,
        _ => return Err("its color depth is not supported"),
    };
    let (w, h) = (w as usize, h as usize);
    let raw = if packed {
        unpack_rows(r, h, w * step)?
    } else {
        r.take(w * h * step)?.to_vec()
    };
    let data = if step == 1 {
        raw
    } else {
        let wide: Vec<u16> = raw
            .chunks_exact(2)
            .map(|b| u16::from_be_bytes([b[0], b[1]]))
            .collect();
        // Photoshop counts to 32768; other programs to 65535.
        let most = wide.iter().max().copied().unwrap_or(0);
        let full = if most > 32768 { 65535 } else { 32768 };
        let eight = |v: &u16| ((u32::from(*v) * 255 + full / 2) / full) as u8;
        wide.iter().map(eight).collect()
    };
    Mask::new(w as u32, h as u32, data).ok_or("its picture is damaged")
}
