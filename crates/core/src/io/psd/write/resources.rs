//! What belongs to the whole file and is no layer: resolution, metadata,
//! channels, saved paths, comps, guides and slices.

use ag_psd::psd::{Psd, WriteOptions};

use super::super::{Warnings, guides, info, raw, slices};
use super::desc::{Desc, Val};
use super::out::Out;
use super::paths::{Inside, records};
use crate::doc::Document;
use crate::doc::kept::KeptFile;

pub type Resource = (u16, String, Vec<u8>);

/// Numbers of the resources written here.
const RESOLUTION: u16 = 1005;
pub const NAMES: u16 = 1006;
const TARGET: u16 = 1024;
const WORK_PATH: u16 = 1025;
const LINKS: u16 = 1026;
const IPTC: u16 = 1028;
const GUIDES: u16 = 1032;
const THUMBNAIL: u16 = 1036;
const ANGLE: u16 = 1037;
const ICC: u16 = 1039;
pub const LONG_NAMES: u16 = 1045;
const ALTITUDE: u16 = 1049;
const SLICES: u16 = 1050;
pub const CHANNEL_IDS: u16 = 1053;
const VERSION: u16 = 1057;
const EXIF: u16 = 1058;
const XMP: u16 = 1060;
const COMPS: u16 = 1065;
const CHOSEN: u16 = 1069;
const GROUPS_ON: u16 = 1072;
pub const SHOWN: u16 = 1077;
const COUNTS: u16 = 1080;
const PATHS: std::ops::RangeInclusive<u16> = 2000..=2997;
const CLIPPING: u16 = 2999;

/// Whether this one is written from the document, so that the file's old one
/// is not wanted.
fn ours(id: u16) -> bool {
    matches!(
        id,
        RESOLUTION | NAMES | TARGET | WORK_PATH | LINKS | IPTC | GUIDES | THUMBNAIL | ANGLE | ICC
            | LONG_NAMES | ALTITUDE | SLICES | CHANNEL_IDS | VERSION | EXIF | XMP | COMPS | CHOSEN
            | GROUPS_ON | SHOWN | COUNTS | CLIPPING
    ) || PATHS.contains(&id)
        // Thumbnails and numbers of older programs.
        || matches!(id, 1033 | 1044 | 1052)
}

/// The ones `ag-psd` writes: resolution, light, XMP, guides, slices, counts.
fn drafted(doc: &Document, warnings: &mut Warnings) -> Vec<Resource> {
    let mut own = info::resources(doc);
    slices::write(doc, &mut own, warnings);
    guides::write(doc, &mut own);
    let psd = Psd {
        width: f64::from(doc.width),
        height: f64::from(doc.height),
        image_resources: Some(own),
        ..Psd::default()
    };
    let write = || ag_psd::write_psd(&psd, &WriteOptions::default());
    let file = std::panic::catch_unwind(std::panic::AssertUnwindSafe(write));
    let file = file.unwrap_or_default();
    let read = raw::parse(&file);
    let all = read.iter().flat_map(|r| &r.resources);
    let wanted = [RESOLUTION, GUIDES, ANGLE, ALTITUDE, SLICES, XMP, COUNTS];
    all.filter(|r| wanted.contains(&r.0))
        .map(|r| (r.0, String::new(), r.1.to_vec()))
        .collect()
}

fn paths(doc: &Document, out: &mut Vec<Resource>) {
    let mut next = *PATHS.start();
    for path in &doc.paths {
        let mut own = Out::default();
        records(&mut own, path, doc.canvas(), Inside::EvenOdd, false);
        if path.work {
            out.push((WORK_PATH, String::new(), own.bytes));
        } else if PATHS.contains(&next) {
            out.push((next, path.name.clone(), own.bytes));
            next += 1;
        }
        if let Some(flat) = path.clipping.filter(|_| !path.work) {
            let mut own = Out::default();
            own.pascal(&path.name, 1);
            own.u32((flat.clamp(0.0, 100.0) * 65_536.0) as u32);
            // How it is filled; Photoshop doesn't look at this.
            own.u16(1);
            out.push((CLIPPING, String::new(), own.bytes));
        }
    }
}

/// The saved paths alone, for a flat JPEG or TIFF.
pub fn only_paths(doc: &Document) -> Vec<u8> {
    let mut all = Vec::new();
    paths(doc, &mut all);
    all.sort_by_key(|r| r.0);
    let mut out = Out::default();
    list(&mut out, &all);
    out.bytes
}

/// The names of the saved paths, where the short ones cannot hold them.
pub fn path_names(doc: &Document) -> super::Block {
    let saved = doc.paths.iter().filter(|p| !p.work);
    let names =
        saved.map(|p| Desc::new("pathInfoClass").with("pathUnicodeName", Val::text(&p.name)));
    let d = Desc::new("pathsDataClass").with("pathList", Val::list(names));
    (*b"pths", d.block())
}

/// The file's number for a comp.
pub fn comp_number(id: u32) -> i32 {
    100_000 + id as i32
}

fn comps(doc: &Document, warnings: &mut Warnings) -> Option<Resource> {
    let all = &doc.extras.comps;
    if all.is_empty() {
        return None;
    }
    if all.iter().any(|c| c.appearance) {
        warnings.file("Layer comps keep which layers show and where they lie, not their look");
    }
    let list = all.iter().map(|c| {
        let keeps = i32::from(c.visibility) | i32::from(c.position) << 1;
        let comment = (!c.comment.is_empty()).then(|| Val::text(&c.comment));
        Desc::new("Comp")
            .with("Nm  ", Val::text(&c.name))
            .maybe("comment", comment)
            .with("compID", Val::Int(comp_number(c.id)))
            .with("capturedInfo", Val::Int(keeps))
    });
    let d = Desc::new("CompList").with("list", Val::list(list));
    Some((COMPS, String::new(), d.block()))
}

/// Says who wrote the file, and that the flattened picture in it is real.
fn version() -> Vec<u8> {
    let mut out = Out::default();
    out.u32(1);
    out.u8(1);
    out.unicode_bare("Photogon");
    out.unicode_bare("Photogon");
    out.u32(1);
    out.bytes
}

/// About the records in the file, in their order.
pub struct Listed {
    /// Which linked set each belongs to; 0 for none.
    pub links: Vec<u16>,
    /// The file's number for the active layer.
    pub active: Option<u32>,
    pub active_at: u16,
}

/// Everything, sorted by number.
pub fn all(
    doc: &Document,
    kept: Option<&KeptFile>,
    listed: &Listed,
    clear: bool,
    warnings: &mut Warnings,
) -> Vec<Resource> {
    let mut out = drafted(doc, warnings);
    super::channel_names::channels(doc, clear, &mut out);
    paths(doc, &mut out);
    // The layers go on speaking of the comps by the file's old numbers as
    // long as nobody changed them.
    let old = kept.filter(|k| k.comps == doc.extras.comps);
    match old.and_then(|k| k.resources.iter().find(|r| r.0 == COMPS)) {
        Some(same) => out.push(same.clone()),
        None => out.extend(comps(doc, warnings)),
    }
    let mut add = |id, data| out.push((id, String::new(), data));
    add(VERSION, version());
    add(TARGET, listed.active_at.to_be_bytes().to_vec());
    let links = listed.links.iter().flat_map(|l| l.to_be_bytes());
    add(LINKS, links.collect());
    add(GROUPS_ON, vec![1; listed.links.len()]);
    if let Some(id) = listed.active {
        let mut own = Out::default();
        own.u16(1);
        own.u32(id);
        add(CHOSEN, own.bytes);
    }
    let meta = &doc.info.meta;
    if !meta.exif.is_empty() {
        add(EXIF, meta.exif.clone());
    }
    if !meta.iptc.is_empty() {
        add(IPTC, meta.iptc.clone());
    }
    if let Some(icc) = &doc.info.icc {
        add(ICC, icc.to_vec());
    }
    // The file's own that mean nothing to Photogon: printing, the timeline
    // and so on. They depend on the picture's size only.
    if let Some(kept) = kept.filter(|k| k.size == (doc.width, doc.height)) {
        out.extend(kept.resources.iter().filter(|r| !ours(r.0)).cloned());
    }
    out.sort_by_key(|r| r.0);
    out
}

pub fn write(out: &mut Out, all: &[Resource]) {
    out.section(false, 1, |out| list(out, all));
}

fn list(out: &mut Out, all: &[Resource]) {
    for (id, name, data) in all {
        out.put(b"8BIM");
        out.u16(*id);
        out.pascal(name, 2);
        out.u32(data.len() as u32);
        out.put(data);
        out.zeros(data.len() % 2);
    }
}
