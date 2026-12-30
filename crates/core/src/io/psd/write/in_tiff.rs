//! The layers and resources of a PSD as the tags of a TIFF.

use super::super::Warnings;
use super::color::colors_of;
use super::file::{deep, notes, parts, shape, tagged};
use super::out::Out;
use crate::doc::Document;

/// What a TIFF keeps of a layered picture: the layers with the blocks of the
/// whole file, and the resources.
pub fn for_tiff(doc: &Document, warnings: &mut Warnings) -> (Vec<u8>, Vec<u8>) {
    let shape = shape(doc, false);
    notes(doc, warnings);
    let parts = colors_of(doc.own(), || parts(doc, shape, warnings));
    let mut out = Out::default();
    out.put(super::super::in_tiff::TITLE);
    tagged(
        &mut out,
        deep(shape).unwrap_or(b"Layr"),
        &parts.layers,
        false,
    );
    parts
        .blocks
        .iter()
        .for_each(|(key, data)| tagged(&mut out, key, data, false));
    // Their length stands before them in a PSD.
    let resources = parts.resources.get(4..).unwrap_or_default().to_vec();
    (out.bytes, resources)
}
