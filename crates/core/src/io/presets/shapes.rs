//! Custom shape files.

use super::gradients::plain;
use crate::io::psd::presets::{Cursor, saved_path};
use crate::vector::custom::CustomShape;

pub fn read(bytes: &[u8]) -> Result<Vec<CustomShape>, String> {
    let mut c = Cursor::new(bytes);
    if c.tag() != Some(*b"cush") || c.u32() != Some(2) {
        return Err("That is no shape file.".into());
    }
    let count = c.u32().unwrap_or(0);
    let mut out = Vec::new();
    for _ in 0..count.min(100_000) {
        let Some((name, own)) = next(&mut c, bytes.len()) else {
            break;
        };
        out.extend(shape(&plain(&name), own));
    }
    Ok(out)
}

fn next<'a>(c: &mut Cursor<'a>, whole: usize) -> Option<(String, Cursor<'a>)> {
    let name = c.unicode()?;
    // The next number lies at a multiple of four in the file.
    let at = whole - c.left();
    c.skip((4 - at % 4) % 4)?;
    let _version = c.u32()?;
    let length = c.u32()? as usize;
    Some((name, Cursor::new(c.take(length)?)))
}

fn shape(name: &str, mut own: Cursor) -> Option<CustomShape> {
    let _id = own.pascal(1)?;
    let [top, left, bottom, right] = [own.i32()?, own.i32()?, own.i32()?, own.i32()?];
    let size = ((right - left).max(1) as f32, (bottom - top).max(1) as f32);
    let path = saved_path(name, own.rest(), size, false)?;
    CustomShape::from_pen(name, &path)
}
