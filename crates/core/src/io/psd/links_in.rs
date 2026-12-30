//! The files that a PSD carries for its smart objects.

use super::raw::{Cursor, Raw};
use super::settings::versioned_long;

/// One of them: its name in the PSD, its own name and what is in it.
pub struct File<'a> {
    pub id: String,
    pub name: String,
    pub data: &'a [u8],
}

/// Reads one record. `None` for a link to a file outside.
fn file(mut c: Cursor<'_>) -> Option<File<'_>> {
    let kind = c.tag()?;
    let _version = c.u32()?;
    let id = c.pascal(1)?;
    let name = c.unicode()?;
    c.skip(8)?; // what made it
    let long = c.length(true)?;
    if c.u8()? != 0 {
        // How it was opened.
        let settings = c.rest();
        c.skip(versioned_long(settings)?)?;
    }
    (&kind == b"liFD" && long > 0).then(|| {
        let data = c.take(long.min(c.left())).unwrap_or_default();
        File { id, name, data }
    })
}

pub fn read<'a>(raw: &Raw<'a>) -> Vec<File<'a>> {
    let mut out = Vec::new();
    let blocks = raw.blocks.iter();
    for (_, data) in blocks.filter(|b| matches!(&b.0, b"lnk2" | b"lnkD" | b"lnk3")) {
        let mut c = Cursor::new(data);
        while let Some(long) = c.length(true).filter(|l| *l > 0) {
            let Some(own) = c.take(long.min(c.left())) else {
                break;
            };
            let _ = c.skip(((4 - long % 4) % 4).min(c.left()));
            out.extend(file(Cursor::new(own)));
        }
    }
    out
}
