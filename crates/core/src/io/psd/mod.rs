//! Photoshop (PSD) import and export through the `ag-psd` crate.

mod adjust_in;
mod adjust_in_more;
mod adjust_inks;
mod adjust_more;
mod adjust_new_in;
mod adjust_new_out;
mod adjust_out;
mod advanced;
mod anchor;
mod anno;
mod artboard;
mod blend;
mod comps_in;
mod effects_in;
mod effects_in_more;
mod effects_rest;
mod engine_in;
mod extras_in;
mod filter_table;
mod filter_table_more;
mod filters_in;
mod filters_tone_in;
pub(crate) mod for_brushes;
mod fx;
mod gradient;
mod guides;
mod import;
mod import_layer;
mod import_tree;
pub mod in_tiff;
mod info;
mod kept_in;
mod links_in;
mod marks;
mod mask;
mod patch;
mod path_in;
mod patterns_in;
pub(in crate::io) mod presets;
pub(in crate::io) mod raw;
mod resources;
pub(crate) mod settings;
mod shape_in;
mod slices;
mod smart_in;
mod stored;
mod swap;
mod swap_desc;
mod swap_layers;
mod swap_more;
mod text_all_in;
mod text_in;
mod text_in_runs;
mod text_out;
mod text_warp;
mod warnings;
mod warp_in;
mod write;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use ag_psd::psd::ReadOptions;

use super::{IoError, Loaded, write_atomic};
use crate::doc::Document;

pub use stored::{Stored, stored};
pub use warnings::Warnings;

/// Parses a PSD or PSB file held in memory.
pub fn from_bytes(bytes: &[u8]) -> Result<Loaded, IoError> {
    let raw =
        raw::parse(bytes).ok_or_else(|| IoError::Psd("it is damaged or not a PSD file".into()))?;
    // The library knows the layers and their settings, but not every colour
    // mode, and no pixels deeper than 8 bits. The pixels are read here, so it
    // can take every file for an RGB one and leave them out.
    let options = ReadOptions {
        use_image_data: Some(true),
        skip_thumbnail: Some(true),
        skip_layer_image_data: Some(true),
        skip_composite_image_data: Some(true),
        ..ReadOptions::default()
    };
    let parse = patch::readable(bytes);
    // A parser bug on a hostile or unusual file must not take the app down.
    let psd = catch_unwind(AssertUnwindSafe(|| ag_psd::read_psd(&parse, &options)))
        .map_err(|_| IoError::Psd("the file could not be parsed".into()))?
        .map_err(|e| IoError::Psd(e.to_string()))?;
    catch_unwind(AssertUnwindSafe(|| import::document(&psd, &raw, bytes)))
        .map_err(|_| IoError::Psd("the file could not be understood".into()))?
}

/// Serialises a document, returning the bytes and what could not be written.
pub fn to_bytes(doc: &Document) -> Result<(Vec<u8>, Vec<String>), IoError> {
    to_bytes_as(doc, false)
}

/// Like `to_bytes`; `large` writes the PSB layout (version 2, with wider
/// length fields) instead of the PSD one.
pub fn to_bytes_as(doc: &Document, large: bool) -> Result<(Vec<u8>, Vec<String>), IoError> {
    let mut warnings = Warnings::default();
    let write = AssertUnwindSafe(|| write::bytes(doc, large, &mut warnings));
    let bytes = catch_unwind(write)
        .map_err(|_| IoError::Psd("the document could not be written".into()))?;
    Ok((bytes, warnings.into_list()))
}

/// The contents of the two tags of a layered TIFF: layers and resources.
pub type TiffParts = (Vec<u8>, Vec<u8>);

/// What a TIFF keeps of a layered picture (see `in_tiff`), and what could not
/// be written.
pub fn for_tiff(doc: &Document) -> Result<(TiffParts, Vec<String>), IoError> {
    let mut warnings = Warnings::default();
    let write = AssertUnwindSafe(|| write::for_tiff(doc, &mut warnings));
    let parts =
        catch_unwind(write).map_err(|_| IoError::Psd("the layers could not be written".into()))?;
    Ok((parts, warnings.into_list()))
}

/// The names and inks of a picture's channels, for a TIFF without layers.
pub fn channel_names(doc: &Document, clear: bool) -> Vec<u8> {
    write::channel_names(doc, clear)
}

/// The saved paths, for a JPEG or TIFF without layers.
pub fn paths_for_flat(doc: &Document) -> Vec<u8> {
    write::only_paths(doc)
}

/// The paths of a JPEG or TIFF, from its resource blocks.
pub fn paths_of_flat(blocks: &[u8], doc: &mut Document) {
    extras_in::saved_paths(resources::listed(blocks), Vec::new(), doc);
}

pub fn load(path: &Path) -> Result<Loaded, IoError> {
    from_bytes(&std::fs::read(path)?)
}

/// Writes a PSD, or a PSB when the path ends in `.psb`.
pub fn save(doc: &Document, path: &Path) -> Result<Vec<String>, IoError> {
    let large = super::extension(path) == "psb";
    let (bytes, warnings) = to_bytes_as(doc, large)?;
    write_atomic(path, &bytes)?;
    Ok(warnings)
}
