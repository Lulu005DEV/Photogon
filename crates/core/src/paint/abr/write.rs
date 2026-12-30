//! Writing brush files, in the layout of version 6 that other programs know
//! best.

use super::preset_out::preset;
use super::tip_out::Shelf;
use crate::io::psd::for_brushes::{Desc, Out, Val, packed_rows, unique, write_tile};
use crate::paint::Mask;
use crate::paint::preset::BrushPreset;

/// The brushes as an `.abr` file.
pub fn write_abr(brushes: &[BrushPreset]) -> Vec<u8> {
    let mut shelf = Shelf::default();
    let records: Vec<Desc> = brushes.iter().map(|b| preset(b, &mut shelf)).collect();
    let mut out = Out::default();
    out.u16(6);
    out.u16(2);
    section(&mut out, b"samp", |o| {
        shelf.tips.iter().for_each(|(id, mask)| sample(o, id, mask));
    });
    section(&mut out, b"patt", |o| {
        for (id, p) in &shelf.textures {
            let from = o.bytes.len();
            o.section(false, 1, |o| write_tile(o, id, p));
            o.pad(from, 4);
        }
    });
    let all = Desc::new("null").with("Brsh", Val::list(records));
    section(&mut out, b"desc", |o| o.put(&all.block()));
    section(&mut out, b"phry", |o| o.put(&folders(brushes).block()));
    out.bytes
}

fn section(out: &mut Out, key: &[u8; 4], write: impl FnOnce(&mut Out)) {
    out.put(b"8BIM");
    out.put(key);
    out.section(false, 4, write);
}

/// Slots for channels in front of the one of a tip, all of them empty.
const EMPTY: usize = 55;

/// One picture, laid out like the pictures in files of Photoshop.
fn sample(out: &mut Out, id: &str, mask: &Mask) {
    let from = out.bytes.len();
    let place = |o: &mut Out| [0, 0, mask.h, mask.w].iter().for_each(|v| o.u32(*v));
    let (sizes, data) = packed_rows(&mask.data, mask.w as usize);
    out.section(false, 1, |o| {
        o.u8(id.len() as u8);
        o.put(id.as_bytes());
        o.u16(1);
        o.u16(0);
        o.u32(3);
        o.section(false, 1, |o| {
            place(o);
            o.u32(EMPTY as u32 + 1);
            (0..EMPTY).for_each(|_| o.u32(0));
            o.u32(1);
            o.section(false, 1, |o| {
                o.u32(8);
                place(o);
                o.u16(8);
                o.u8(1);
                sizes.iter().for_each(|s| o.u16(*s as u16));
                o.put(&data);
            });
            // No masks behind them.
            o.u32(0);
            o.u32(0);
        });
    });
    out.pad(from, 4);
}

/// Which brush lies in which folder: a flat list with the start and the end
/// of every folder. The brushes keep their order. Without folders it is empty.
fn folders(brushes: &[BrushPreset]) -> Desc {
    let mut list = Vec::new();
    if brushes.iter().all(|b| b.folder.is_empty()) {
        return Desc::new("null").with("hierarchy", Val::list(list));
    }
    let mut open = "";
    for b in brushes {
        if b.folder != open {
            if !open.is_empty() {
                list.push(Desc::new("groupEnd"));
            }
            open = &b.folder;
            if !open.is_empty() {
                let own = Desc::new("Grup")
                    .with("Nm  ", Val::text(open))
                    .with("zuid", Val::Text(unique(("folder", open))));
                list.push(own);
            }
        }
        list.push(Desc::new("preset"));
    }
    if !open.is_empty() {
        list.push(Desc::new("groupEnd"));
    }
    Desc::new("null").with("hierarchy", Val::list(list))
}
