//! Writing one picture at several sizes, such as `photo.png` and `photo@2x.png`.

use std::path::{Path, PathBuf};

use super::export::{ExportFormat, export_with};
use super::options::Options;
use super::{IoError, Resize};
use crate::doc::Document;

/// One size to write, and the text added to the file name before the
/// extension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Size {
    pub resize: Resize,
    pub suffix: String,
}

impl Size {
    /// A size with the suffix `Resize::suffix` suggests.
    pub fn of(resize: Resize) -> Self {
        Self {
            resize,
            suffix: resize.suffix(),
        }
    }
}

/// The files written, and what their formats could not keep.
#[derive(Debug, Default)]
pub struct Done {
    pub files: Vec<PathBuf>,
    pub notes: Vec<String>,
}

/// Characters that cannot be in a file name on Windows (and `/` elsewhere).
pub(crate) fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| {
            !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()
        })
        .collect()
}

/// The file name for each size, or an error if two would be the same.
pub fn names(stem: &str, format: ExportFormat, sizes: &[Size]) -> Result<Vec<String>, IoError> {
    let names: Vec<String> = sizes
        .iter()
        .map(|s| format!("{stem}{}.{}", plain(&s.suffix), format.extension()))
        .collect();
    for (i, name) in names.iter().enumerate() {
        if names[..i].iter().any(|n| n.eq_ignore_ascii_case(name)) {
            return Err(IoError::Unsupported(format!(
                "two sizes would both be written as {name}; give them different suffixes"
            )));
        }
    }
    Ok(names)
}

/// Writes every size into `folder`. Nothing is written if two sizes would
/// share a file name.
pub fn export_sizes(
    doc: &Document,
    folder: &Path,
    stem: &str,
    format: ExportFormat,
    options: Options,
    sizes: &[Size],
) -> Result<Done, IoError> {
    let names = names(stem, format, sizes)?;
    let mut done = Done::default();
    for (size, name) in sizes.iter().zip(names) {
        let path = folder.join(name);
        let here = Options {
            resize: size.resize,
            ..options
        };
        for note in export_with(doc, &path, format, here)? {
            if !done.notes.contains(&note) {
                done.notes.push(note);
            }
        }
        done.files.push(path);
    }
    Ok(done)
}
