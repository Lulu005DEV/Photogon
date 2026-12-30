//! What a PSD holds beside its layers: alpha and spot channels, saved paths
//! and which layers are linked.

use ag_psd::descriptor::DescriptorValue as V;

use super::path_in;
use super::raw::{Cursor, Raw, picture};
use crate::doc::{ChannelKind, Document, LayerId};

/// Channel names in 16-bit letters, and the older short ones.
const NAMES: u16 = 1045;
const SHORT_NAMES: u16 = 1006;
/// How each extra channel is shown: a mask, or an ink of its own.
const SHOWN: u16 = 1077;
const WORK_PATH: u16 = 1025;

fn names(raw: &Raw) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(data) = raw.resource(NAMES) {
        let mut c = Cursor::new(data);
        while let Some(name) = c.unicode() {
            out.push(name);
        }
    } else if let Some(data) = raw.resource(SHORT_NAMES) {
        let mut c = Cursor::new(data);
        while let Some(name) = c.pascal(1) {
            out.push(name);
        }
    }
    out
}

/// The ink of each channel; `None` for one that is a mask.
fn inks(raw: &Raw) -> Vec<Option<([u8; 4], u8)>> {
    let mut c = Cursor::new(raw.resource(SHOWN).unwrap_or_default());
    let _version = c.u32();
    let mut out = Vec::new();
    while let Some(mut one) = c.take(13).map(Cursor::new) {
        let read = |c: &mut Cursor| {
            let space = c.u16()?;
            let v = [c.u16()?, c.u16()?, c.u16()?, c.u16()?];
            let solidity = c.u16()?.min(100) as u8;
            Some((space, v, solidity, c.u8()?))
        };
        let Some((space, v, solidity, kind)) = read(&mut one) else {
            break;
        };
        out.push((kind == 2).then(|| (super::raw::setting::numbered(space, v), solidity)));
    }
    out
}

/// What a file says of one of its extra channels: its name, and the color and
/// solidity of a spot ink.
pub type About = (Option<String>, Option<([u8; 4], u8)>);

/// The same for each of them.
pub fn about(raw: &Raw) -> Vec<About> {
    let (names, inks) = (names(raw), inks(raw));
    let one = |i: usize| {
        let name = names.get(i).filter(|n| !n.is_empty()).cloned();
        (name, inks.get(i).copied().flatten())
    };
    (0..names.len().max(inks.len())).map(one).collect()
}

pub fn channels(raw: &Raw, doc: &mut Document) {
    let (names, inks) = (names(raw), inks(raw));
    // The names count the transparency channel too, where there is one.
    let planes = picture::extra(raw);
    let told = names.len() > planes.len() && names[0] == "Transparency";
    let skip = usize::from(told || raw.clear && names.len() + raw.inks() == raw.channels);
    for (i, plane) in planes.into_iter().enumerate() {
        let name = names.get(i + skip).filter(|n| !n.is_empty()).cloned();
        let kind = match inks.get(i + skip).copied().flatten() {
            Some((color, solidity)) => ChannelKind::Spot { color, solidity },
            None => ChannelKind::Alpha,
        };
        let id = doc.add_channel(name, kind, plane);
        // Inks are stored as light: white is none.
        if matches!(kind, ChannelKind::Spot { .. }) {
            doc.invert_channel(id);
        }
    }
}

/// The full names of the saved paths, which some files have besides the
/// short ones.
fn path_names(raw: &Raw) -> Vec<String> {
    let Some((_, block)) = raw.blocks.iter().find(|b| &b.0 == b"pths") else {
        return Vec::new();
    };
    let Some(d) = super::settings::versioned(block) else {
        return Vec::new();
    };
    let Some(V::List(all)) = d.get("pathList") else {
        return Vec::new();
    };
    let name = |v: &V| match v {
        V::Descriptor(d) => match d.get("pathUnicodeName") {
            Some(V::Text(t)) => t.trim_end_matches('\0').to_owned(),
            _ => String::new(),
        },
        _ => String::new(),
    };
    all.iter().map(name).collect()
}

pub fn paths(raw: &Raw, bytes: &[u8], doc: &mut Document) {
    let full = path_names(raw);
    saved_paths(super::resources::named(bytes), full, doc);
}

/// The saved paths, the Work Path and which of them is the clipping path.
/// `full` has the names that are too long or not plain enough for a record.
pub fn saved_paths<'a>(
    records: impl Iterator<Item = (u16, String, &'a [u8])>,
    full: Vec<String>,
    doc: &mut Document,
) {
    const CLIPPING: u16 = 2999;
    let size = (doc.width as f32, doc.height as f32);
    let mut full = full.into_iter();
    let mut short = Vec::new();
    for (id, name, data) in records {
        if id == CLIPPING {
            let mut c = Cursor::new(data);
            let (name, flat) = (c.pascal(1), c.u32());
            let at = short.iter().position(|n| Some(n) == name.as_ref());
            if let Some(path) = at.and_then(|i| doc.paths.get_mut(i)) {
                path.clipping = Some(flat.unwrap_or(0) as f32 / 65_536.0);
            }
            continue;
        }
        let work = id == WORK_PATH;
        if !work && !(2000..=2997).contains(&id) {
            continue;
        }
        let long = match work {
            true => Some("Work Path".to_owned()),
            false => full.next().filter(|n| !n.is_empty()),
        };
        let long = long.unwrap_or_else(|| name.clone());
        if let Some(path) = path_in::saved(&long, data, size, work) {
            doc.paths.push(path);
            short.push(name);
        }
    }
}

/// Which layers move together. The file has a number for every record.
pub fn links(raw: &Raw, ids: &[(usize, LayerId)], doc: &mut Document) {
    const LINKS: u16 = 1026;
    let data = raw.resource(LINKS).unwrap_or_default();
    let sets: Vec<u32> = data
        .chunks_exact(2)
        .map(|b| u32::from(u16::from_be_bytes([b[0], b[1]])))
        .collect();
    for &(at, id) in ids {
        if let (Some(set), Some(layer)) = (sets.get(at), doc.layer_mut(id)) {
            layer.props.link = *set;
        }
    }
}
