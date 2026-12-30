//! The pattern tiles that go into a PSD, and the names its layers call them
//! by.

use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};

use super::out::Out;
use super::pack::packed_rows;
use crate::fill::{Pattern, PatternFill, PatternRef};

/// A name in the form Photoshop gives to patterns and files, always the same
/// for the same `what`.
pub fn unique(what: impl Hash) -> String {
    let part = |salt: u8| {
        let mut h = DefaultHasher::new();
        (salt, &what).hash(&mut h);
        h.finish()
    };
    let (a, b) = (part(1), part(2));
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        a >> 32,
        (a >> 16) & 0xffff,
        a & 0xffff,
        b >> 48,
        b & 0xffff_ffff_ffff
    )
}

pub struct Book<'a> {
    library: &'a [Pattern],
    /// Names from the file the document came from, by the pattern's number.
    known: HashMap<u32, String>,
    used: BTreeMap<String, Pattern>,
}

impl<'a> Book<'a> {
    pub fn new(library: &'a [Pattern], known: HashMap<u32, String>) -> Self {
        let mut book = Self {
            library,
            known,
            used: BTreeMap::new(),
        };
        // Patterns defined in the picture go along even if no layer has them.
        for p in library {
            let id = book.id(p);
            book.used.insert(id, p.clone());
        }
        book
    }

    fn id(&self, p: &Pattern) -> String {
        let known = self.known.get(&p.id).cloned();
        known.unwrap_or_else(|| unique((&p.name, p.w, p.h, p.pixels.as_slice())))
    }

    /// What a layer calls the pattern: its name, and its name in the file.
    pub fn name(&mut self, fill: &PatternFill) -> (String, String) {
        let mut tile = fill.tile(self.library);
        if let PatternRef::Builtin(b) = fill.pattern {
            tile.name = b.name().to_owned();
            tile.id = 0;
        }
        let id = self.id(&tile);
        let name = tile.name.clone();
        self.used.entry(id.clone()).or_insert(tile);
        (name, id)
    }

    /// The block with the tiles; nothing if there are none. `skip` names the
    /// ones that are in the file already.
    pub fn block(&self, skip: impl Fn(&str) -> bool) -> Vec<u8> {
        let mut out = Out::default();
        for (id, tile) in self.used.iter().filter(|(id, _)| !skip(id)) {
            out.section(false, 1, |o| write_tile(o, id, tile));
            out.pad(0, 4);
        }
        out.bytes
    }
}

/// One tile: its colors, and how clear it is where it is not solid.
pub fn write_tile(out: &mut Out, id: &str, p: &Pattern) {
    const RGB: u32 = 3;
    /// Room for this many colors, then one for a mask and one for clearness.
    const ROOM: u32 = 24;
    let (w, h) = (p.w as usize, p.h as usize);
    out.u32(1);
    out.u32(RGB);
    out.u16(p.h as u16);
    out.u16(p.w as u16);
    out.unicode(&p.name);
    out.pascal(id, 1);
    let rect = |o: &mut Out| [0, 0, p.h, p.w].iter().for_each(|v| o.u32(*v));
    let plane = |o: &mut Out, k: usize| {
        let bytes: Vec<u8> = p.pixels.iter().map(|c| c[k]).collect();
        o.u32(1);
        o.section(false, 1, |o| {
            o.u32(8);
            rect(o);
            o.u16(8);
            o.u8(1);
            let (sizes, data) = packed_rows(&bytes, w);
            sizes.iter().for_each(|s| o.u16(*s as u16));
            o.put(&data);
        });
    };
    debug_assert_eq!(p.pixels.len(), w * h);
    let clear = p.pixels.iter().any(|c| c[3] < 255);
    out.u32(3);
    out.section(false, 1, |o| {
        rect(o);
        o.u32(ROOM);
        (0..3).for_each(|k| plane(o, k));
        o.zeros((ROOM as usize - 3 + 1) * 4);
        if clear {
            plane(o, 3);
        } else {
            o.u32(0);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_steady_and_differ() {
        assert_eq!(unique("a"), unique("a"));
        assert_ne!(unique("a"), unique("b"));
        assert_eq!(unique("a").len(), 36);
    }
}
