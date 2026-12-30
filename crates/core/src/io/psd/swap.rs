//! Turns the layers of a little-endian TIFF the other way round, which is how
//! a PSD has them. Blocks whose numbers are not known here are left out.

use super::raw::Cursor;
use super::swap_desc as desc;
use super::swap_more as more;
use super::write::Out;

/// Reads numbers with the smallest byte first and puts them down with the
/// largest first.
pub struct Turn<'a> {
    pub from: Cursor<'a>,
    pub to: Out,
}

impl<'a> Turn<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self {
            from: Cursor::new(bytes),
            to: Out::default(),
        }
    }

    fn turned<const N: usize>(&mut self) -> Option<[u8; N]> {
        let mut own: [u8; N] = self.from.take(N)?.try_into().ok()?;
        own.reverse();
        self.to.put(&own);
        Some(own)
    }

    pub fn u16(&mut self) -> Option<u16> {
        self.turned().map(u16::from_be_bytes)
    }

    pub fn u32(&mut self) -> Option<u32> {
        self.turned().map(u32::from_be_bytes)
    }

    pub fn f64(&mut self) -> Option<f64> {
        self.turned().map(f64::from_be_bytes)
    }

    pub fn u64(&mut self) -> Option<u64> {
        self.turned().map(u64::from_be_bytes)
    }

    /// A key of four letters.
    pub fn code(&mut self) -> Option<[u8; 4]> {
        self.turned()
    }

    /// Bytes that have no direction.
    pub fn plain(&mut self, count: usize) -> Option<()> {
        self.to.put(self.from.take(count)?);
        Some(())
    }

    pub fn left(&self) -> usize {
        self.from.left()
    }
}

/// Every pair of bytes the other way round.
fn pairs(bytes: &[u8]) -> Vec<u8> {
    let (whole, rest) = bytes.as_chunks::<2>();
    let mut out: Vec<u8> = whole.iter().flat_map(|[a, b]| [*b, *a]).collect();
    out.extend(rest);
    out
}

/// Text led by its length.
pub fn text(t: &mut Turn) -> Option<()> {
    let count = t.u32()?;
    (0..count).try_for_each(|_| t.u16().map(drop))
}

/// Points of a path: a kind and either six numbers or a few short ones.
fn path(t: &mut Turn) -> Option<()> {
    t.u32()?;
    t.u32()?;
    while t.left() >= 26 {
        match t.u16()? {
            0 | 3 | 6 | 8 => (0..12).try_for_each(|_| t.u16().map(drop))?,
            _ => (0..6).try_for_each(|_| t.u32().map(drop))?,
        }
    }
    Some(())
}

fn type_tool(t: &mut Turn) -> Option<()> {
    t.u16()?;
    (0..6).try_for_each(|_| t.f64().map(drop))?;
    for _ in 0..2 {
        t.u16()?;
        t.u32()?;
        desc::settings(t)?;
    }
    while t.left() >= 4 {
        t.u32()?;
    }
    Some(())
}

/// The content of one block; `None` for one that is not known.
fn content(key: &[u8; 4], data: &[u8]) -> Option<Vec<u8>> {
    let mut t = Turn::new(data);
    match key {
        b"luni" => text(&mut t)?,
        b"lyid" | b"lspf" => drop(t.u32()?),
        b"lsct" | b"lsdk" => {
            t.u32()?;
            if t.left() >= 8 {
                t.code()?;
                t.code()?;
            }
            if t.left() >= 4 {
                t.u32()?;
            }
        }
        b"fxrp" => {
            t.f64()?;
            t.f64()?;
        }
        b"clbl" | b"infx" | b"knko" | b"lmgm" | b"vmgm" | b"tsly" | b"nvrt" => {
            return Some(data.to_vec());
        }
        // One byte and three empty ones, which some programs take for a number.
        b"iOpa" => return Some(vec![*data.iter().max()?, 0, 0, 0]),
        b"SoLd" => {
            t.code()?;
            t.u32()?;
            t.u32()?;
            desc::settings(&mut t)?;
        }
        b"lnk2" | b"lnkD" | b"lnk3" => return more::files(data),
        b"Patt" | b"Pat2" | b"Pat3" => return more::patterns(data),
        b"vmsk" | b"vsms" => path(&mut t)?,
        b"TySh" => type_tool(&mut t)?,
        b"SoCo" | b"GdFl" | b"PtFl" | b"vstk" | b"CgEd" | b"vibA" | b"blwh" | b"artb" => {
            t.u32()?;
            desc::settings(&mut t)?;
        }
        b"lfx2" | b"lfxs" | b"lmfx" | b"vscg" => {
            if key == b"vscg" {
                t.code()?;
            } else {
                t.u32()?;
            }
            t.u32()?;
            desc::settings(&mut t)?;
        }
        b"Layr" => return super::swap_layers::layers(data, 1),
        b"Lr16" => return super::swap_layers::layers(data, 2),
        b"Lr32" => return super::swap_layers::layers(data, 4),
        // Nothing but short numbers.
        b"lclr" | b"selc" | b"mixr" | b"thrs" | b"post" | b"brit" => return Some(pairs(data)),
        _ => more::adjustment(key, &mut t)?,
    }
    Some(t.to.bytes)
}

/// Blocks one after another; `pad` is what their lengths are rounded up to.
pub fn blocks(bytes: &[u8], pad: usize) -> Vec<u8> {
    let mut c = Cursor::new(bytes);
    let mut out = Out::default();
    let turned = |c: &mut Cursor| {
        let mut code = c.tag()?;
        code.reverse();
        Some(code)
    };
    while let Some(signature) = turned(&mut c).filter(|s| s == b"8BIM") {
        let (Some(key), Some(length)) = (turned(&mut c), c.tag()) else {
            break;
        };
        let length = u32::from_le_bytes(length) as usize;
        let Some(data) = c.take(length) else { break };
        if !c.rest().starts_with(b"MIB8") {
            let _ = c.skip((length.next_multiple_of(pad) - length).min(c.left()));
        }
        if let Some(own) = content(&key, data) {
            out.put(&signature);
            out.put(&key);
            out.section(false, pad, |o| o.put(&own));
        }
    }
    out.bytes
}
