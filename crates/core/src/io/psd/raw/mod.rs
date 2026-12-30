//! The parts of a PSD file that `ag-psd` leaves out: its pixels at their own
//! depth and in their own colour mode, and the blocks it does not know.
//!
//! Written from Adobe's published "Photoshop File Formats Specification".

mod channel;
pub mod color;
mod cursor;
mod layers;
pub mod picture;
pub mod setting;
pub mod sheet;

pub use cursor::Cursor;
pub use layers::{MaskData, RawLayer};

/// Colour modes by the number a file stores.
pub const BITMAP: u16 = 0;
pub const GRAY: u16 = 1;
pub const INDEXED: u16 = 2;
pub const RGB: u16 = 3;
pub const CMYK: u16 = 4;
pub const MULTICHANNEL: u16 = 7;
pub const DUOTONE: u16 = 8;
pub const LAB: u16 = 9;

/// A tagged block: its key and what it holds.
pub type Block<'a> = ([u8; 4], &'a [u8]);

/// One file, cut into its parts. Nothing is decoded yet.
pub struct Raw<'a> {
    /// The PSB layout, with wide lengths.
    pub wide: bool,
    /// How many channels the flattened picture has.
    pub channels: usize,
    pub width: u32,
    pub height: u32,
    pub bits: u16,
    pub mode: u16,
    /// The colour table of an indexed file, or a duotone's settings.
    pub table: &'a [u8],
    pub resources: Vec<(u16, &'a [u8])>,
    /// Every layer record, bottom first, group ends included.
    pub layers: Vec<RawLayer<'a>>,
    /// The first extra channel of the flattened picture is its transparency.
    pub clear: bool,
    /// Blocks that belong to the whole file.
    pub blocks: Vec<Block<'a>>,
    /// The flattened picture: its compression and data.
    pub merged: &'a [u8],
}

/// Tagged blocks one after another. `pad` is what their lengths are rounded
/// up to.
fn blocks<'a>(mut c: Cursor<'a>, wide: bool, pad: usize) -> Vec<Block<'a>> {
    const WIDE: [&[u8; 4]; 13] = [
        b"LMsk", b"Lr16", b"Lr32", b"Layr", b"Mt16", b"Mt32", b"Mtrn", b"Alph", b"FMsk", b"lnk2",
        b"FEid", b"FXid", b"PxSD",
    ];
    let mut out = Vec::new();
    while let Some(signature) = c.tag() {
        if !matches!(&signature, b"8BIM" | b"8B64") {
            break;
        }
        let Some(key) = c.tag() else { break };
        let long = wide && (&signature == b"8B64" || WIDE.contains(&&key));
        let Some(length) = c.length(long) else { break };
        let Some(data) = c.take(length.min(c.left())) else {
            break;
        };
        out.push((key, data));
        let over = length % pad;
        // Some writers do not pad; the next signature tells.
        if over > 0 && !c.rest().starts_with(b"8B") {
            let _ = c.skip((pad - over).min(c.left()));
        }
    }
    out
}

fn resources(mut c: Cursor<'_>) -> Vec<(u16, &[u8])> {
    let mut out = Vec::new();
    while let Some(signature) = c.tag() {
        if !matches!(&signature, b"8BIM" | b"MeSa" | b"AgHg" | b"PHUT" | b"DCSR") {
            break;
        }
        let (Some(id), Some(_)) = (c.u16(), c.pascal(2)) else {
            break;
        };
        let Some(length) = c.u32() else { break };
        let Some(data) = c.take(length as usize) else {
            break;
        };
        let _ = c.skip((data.len() % 2).min(c.left()));
        out.push((id, data));
    }
    out
}

/// Whether `held` bytes can unpack to that many pixels of one channel. No
/// packing in use makes data more than about a thousand times smaller.
pub fn can_hold(pixels: u64, bits: u16, held: usize) -> bool {
    const TIGHTEST: u64 = 1200;
    let size = pixels.saturating_mul(u64::from(bits)) / 8;
    size <= (held as u64 + 64).saturating_mul(TIGHTEST)
}

/// Cuts a file into its parts; `None` if it is not a PSD or PSB at all, or
/// not a whole one.
pub fn parse(bytes: &[u8]) -> Option<Raw<'_>> {
    let mut c = Cursor::new(bytes);
    if &c.tag()? != b"8BPS" {
        return None;
    }
    let wide = match c.u16()? {
        1 => false,
        2 => true,
        _ => return None,
    };
    c.skip(6)?;
    let channels = usize::from(c.u16()?);
    let (height, width) = (c.u32()?, c.u32()?);
    let (bits, mode) = (c.u16()?, c.u16()?);
    // A size that the file cannot fill comes from damage to these numbers.
    if !can_hold(u64::from(width) * u64::from(height), bits, bytes.len()) {
        return None;
    }
    let table = c.section(false)?.rest();
    let resources = resources(c.section(false)?);
    let mut raw = Raw {
        wide,
        channels,
        width,
        height,
        bits,
        mode,
        table,
        resources,
        layers: Vec::new(),
        clear: false,
        blocks: Vec::new(),
        merged: &[],
    };
    if let Some(mut all) = c.section(wide) {
        if let Some(info) = all.section(wide) {
            (raw.layers, raw.clear) = layers::read(info, wide).unwrap_or_default();
        }
        let _ = all.section(false); // the global mask
        raw.blocks = blocks(all, wide, 4);
        // Files deeper than 8 bits keep their layers in a block of their own.
        for (key, data) in &raw.blocks {
            if matches!(key, b"Lr16" | b"Lr32" | b"Layr") && raw.layers.is_empty() {
                let read = layers::read(Cursor::new(data), wide);
                (raw.layers, raw.clear) = read.unwrap_or_default();
            }
        }
    }
    raw.merged = c.rest();
    Some(raw)
}

impl<'a> Raw<'a> {
    /// Photogon wrote this file.
    pub fn is_own(&self) -> bool {
        const VERSION: u16 = 1057;
        let name: Vec<u8> = "Photogon"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        self.resource(VERSION)
            .is_some_and(|v| v.windows(name.len()).any(|w| w == name))
    }

    pub fn resource(&self, id: u16) -> Option<&'a [u8]> {
        self.resources.iter().find(|r| r.0 == id).map(|r| r.1)
    }

    /// A block of the whole file.
    pub fn block(&self, key: &[u8; 4]) -> Option<&'a [u8]> {
        self.blocks.iter().find(|b| &b.0 == key).map(|b| b.1)
    }

    /// How many channels make up a colour in this mode.
    pub fn inks(&self) -> usize {
        match self.mode {
            RGB | LAB => 3,
            CMYK => 4,
            MULTICHANNEL => self.channels,
            _ => 1,
        }
    }
}
