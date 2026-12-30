//! Exporting every slice as a file of its own.

use std::path::{Path, PathBuf};

use super::IoError;
use super::export::{ExportFormat, export};
use crate::doc::{Document, SliceFormat};
use crate::transform::crop;

/// What an export of slices wrote.
#[derive(Debug, Default)]
pub struct SliceExport {
    pub files: Vec<PathBuf>,
    /// Things the formats could not keep, said once each.
    pub notes: Vec<String>,
}

/// A name that is safe in a file name on any system.
fn safe(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "slice".into()
    } else {
        trimmed.to_owned()
    }
}

/// Writes `stem_name.ext` into `folder` for each slice of `doc`. Slices
/// whose names would collide get their number added.
pub fn export_slices(doc: &Document, folder: &Path, stem: &str) -> Result<SliceExport, IoError> {
    let mut out = SliceExport::default();
    let mut taken: Vec<String> = Vec::new();
    for slice in &doc.extras.marks.slices {
        let mut cut = doc.clone();
        // A slice as large as the picture needs no cropping.
        crop(&mut cut, slice.rect, true);
        let format = match slice.format {
            SliceFormat::Png => ExportFormat::Png,
            SliceFormat::Jpeg => ExportFormat::Jpeg(90),
        };
        let mut name = format!("{}_{}", safe(stem), safe(&slice.name));
        if taken.contains(&name) {
            name = format!("{name}_{}", slice.id);
        }
        taken.push(name.clone());
        let path = folder.join(format!("{name}.{}", slice.format.extension()));
        for note in export(&cut, &path, format)? {
            if !out.notes.contains(&note) {
                out.notes.push(note);
            }
        }
        out.files.push(path);
    }
    Ok(out)
}
