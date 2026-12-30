//! Layer records: where a layer lies, its channels, its masks and its blocks.

use super::{Block, Cursor, blocks};

#[derive(Default)]
pub struct MaskData {
    /// Top, left, bottom, right.
    pub rect: [i32; 4],
    /// What lies outside the rectangle.
    pub outside: u8,
    pub flags: u8,
}

impl MaskData {
    pub fn relative(&self) -> bool {
        self.flags & 1 != 0
    }

    pub fn off(&self) -> bool {
        self.flags & 2 != 0
    }

    /// Drawn by Photoshop from something else (the vector mask), so not a
    /// mask of its own.
    pub fn rendered(&self) -> bool {
        self.flags & 8 != 0
    }
}

pub struct RawLayer<'a> {
    /// Top, left, bottom, right.
    pub rect: [i32; 4],
    /// Channel numbers and their data, compression first. 0, 1, 2 and 3 are
    /// colours, -1 is transparency, -2 the mask and -3 the user's own mask
    /// where -2 has the vector mask in it.
    pub channels: Vec<(i16, &'a [u8])>,
    pub mask: Option<MaskData>,
    /// The mask the user painted, when `mask` is a mix of it and others.
    pub real: Option<MaskData>,
    /// Density (0 to 1) and feather of the mask and of the vector mask.
    pub softness: [Option<f64>; 4],
    pub blocks: Vec<Block<'a>>,
    /// From the start of the record on, and the part of it about masks.
    pub record: &'a [u8],
    pub mask_part: &'a [u8],
}

impl<'a> RawLayer<'a> {
    pub fn block(&self, key: &[u8; 4]) -> Option<&'a [u8]> {
        self.blocks.iter().find(|b| &b.0 == key).map(|b| b.1)
    }

    pub fn channel(&self, id: i16) -> Option<&'a [u8]> {
        self.channels.iter().find(|c| c.0 == id).map(|c| c.1)
    }

    /// The record that closes a group, not a layer.
    pub fn ends_group(&self) -> bool {
        let divider = self.block(b"lsct").or_else(|| self.block(b"lsdk"));
        divider.and_then(|d| Cursor::new(d).u32()) == Some(3)
    }
}

fn rect(c: &mut Cursor) -> Option<[i32; 4]> {
    Some([c.i32()?, c.i32()?, c.i32()?, c.i32()?])
}

/// The mask record. Whether the user's own mask is in it can only be told
/// from the channel list (`real`), and it comes before the parameters, not
/// after them as Adobe's document has it.
fn masks(mut c: Cursor, real: bool, layer: &mut RawLayer) -> Option<()> {
    if c.left() < 18 {
        return None;
    }
    let mut mask = MaskData {
        rect: rect(&mut c)?,
        outside: c.u8()?,
        flags: c.u8()?,
    };
    if real && c.left() >= 18 {
        let (flags, outside) = (c.u8()?, c.u8()?);
        layer.real = Some(MaskData {
            rect: rect(&mut c)?,
            outside,
            flags,
        });
    }
    if mask.flags & 16 != 0 {
        softness(&mut c, layer);
    }
    mask.flags &= 0x0f;
    layer.mask = Some(mask);
    Some(())
}

fn softness(c: &mut Cursor, layer: &mut RawLayer) -> Option<()> {
    let has = c.u8()?;
    for i in 0..4 {
        if has & (1 << i) != 0 {
            layer.softness[i] = Some(if i % 2 == 0 {
                f64::from(c.u8()?) / 255.0
            } else {
                c.f64()?
            });
        }
    }
    Some(())
}

/// The records, and then their channels' data. The second value tells whether
/// the flattened picture's first extra channel is transparency.
pub fn read(mut c: Cursor<'_>, wide: bool) -> Option<(Vec<RawLayer<'_>>, bool)> {
    let count = c.i16()?;
    let mut out = Vec::new();
    let mut sizes: Vec<Vec<(i16, usize)>> = Vec::new();
    for _ in 0..count.unsigned_abs() {
        let record = c.rest();
        let rect = rect(&mut c)?;
        let channels = c.u16()?;
        let mut own = Vec::new();
        for _ in 0..channels {
            own.push((c.i16()?, c.length(wide)?));
        }
        c.skip(4 + 4 + 4)?; // signature, blend mode, opacity and flags
        let mut layer = RawLayer {
            rect,
            channels: Vec::new(),
            mask: None,
            real: None,
            softness: [None; 4],
            blocks: Vec::new(),
            record,
            mask_part: &[],
        };
        let mut extra = c.section(false)?;
        if let Some(data) = extra.section(false) {
            let real = own.iter().any(|c| c.0 == -3);
            layer.mask_part = data.rest();
            let _ = masks(data, real, &mut layer);
        }
        let _ = extra.section(false); // Blend If
        let _ = extra.pascal(4);
        layer.blocks = blocks(extra, wide, 2);
        sizes.push(own);
        out.push(layer);
    }
    for (layer, own) in out.iter_mut().zip(sizes) {
        for (id, size) in own {
            // A file cut short loses the channels at its end, no more.
            let data = c.take(size.min(c.left())).unwrap_or_default();
            layer.channels.push((id, data));
        }
    }
    Some((out, count < 0))
}
