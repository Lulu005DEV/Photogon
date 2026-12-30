//! What a PSD says about the channels next to the colors: names, inks, order.

use super::out::Out;
use super::resources::{CHANNEL_IDS, LONG_NAMES, NAMES, Resource, SHOWN, write};
use crate::doc::{ChannelKind, Document, SheetInk};
use crate::mode::ColorMode;

pub fn channels(doc: &Document, clear: bool, out: &mut Vec<Resource>) {
    let mut names: Vec<(String, ChannelKind)> = Vec::new();
    if clear {
        names.push(("Transparency".into(), ChannelKind::Alpha));
    }
    if doc.info.mode == ColorMode::Multichannel {
        // Its channels are the picture's layers.
        let sheets = doc.root().iter().filter_map(|id| doc.layer(*id));
        names.extend(sheets.map(|l| {
            let SheetInk { color, solidity } = l.props.ink.unwrap_or_default();
            (l.props.name.clone(), ChannelKind::Spot { color, solidity })
        }));
    }
    names.extend(doc.channels().iter().map(|c| (c.name.clone(), c.kind)));
    if names.is_empty() {
        return;
    }
    let (mut short, mut long, mut ids, mut shown) = (
        Out::default(),
        Out::default(),
        Out::default(),
        Out::default(),
    );
    shown.u32(1);
    for (i, (name, kind)) in names.iter().enumerate() {
        short.pascal(name, 1);
        long.unicode(name);
        // Transparency is number 0, the others start at 1.
        ids.u32(if clear { i } else { i + 1 } as u32);
        let (color, solidity, kind) = match kind {
            ChannelKind::Alpha => ([255, 0, 0, 255], if i == 0 && clear { 100 } else { 50 }, 1),
            ChannelKind::Spot { color, solidity } => (*color, *solidity, 2),
        };
        shown.u16(0);
        (0..3).for_each(|k| shown.u16(u16::from(color[k]) * 257));
        shown.u16(0);
        shown.u16(u16::from(solidity));
        shown.u8(kind);
    }
    out.push((NAMES, String::new(), short.bytes));
    out.push((LONG_NAMES, String::new(), long.bytes));
    out.push((CHANNEL_IDS, String::new(), ids.bytes));
    out.push((SHOWN, String::new(), shown.bytes));
}

/// Only the channels' names and inks, as they stand in a file.
pub fn names(doc: &Document, clear: bool) -> Vec<u8> {
    let mut all = Vec::new();
    channels(doc, clear, &mut all);
    let mut out = Out::default();
    write(&mut out, &all);
    // Their length stands before them in a PSD.
    out.bytes.get(4..).unwrap_or_default().to_vec()
}
