//! Reading and writing documents.

mod anim_out;
pub mod avif;
mod avif_out;
pub mod contours;
mod decode;
mod deep;
mod embed;
mod error;
pub mod export;
mod flat;
mod frames;
pub mod heic;
mod icc;
pub mod import;
mod jpeg_in;
mod jpeg_out;
pub mod layered;
pub mod meta;
mod notes;
pub mod options;
pub mod parts;
pub mod pdf;
mod pdf_out;
mod plates;
mod png_out;
mod prepare;
pub mod presets;
pub mod project;
pub mod psd;
pub mod raw;
pub mod resize;
pub mod save_as;
pub mod sizes;
pub mod slices;
pub mod slides;
pub mod svg;
mod svg_out;
mod svg_parts;
mod tiff_file;
mod tiff_in;
mod tiff_out;
mod tiff_own;
mod tiff_tags;
mod webp_time;

pub use error::IoError;
pub use export::{ExportFormat, Rendered, encoded_size, export, export_with, rendered};
pub use options::{JpegStyle, MetaKeep, Options, PdfPage, PngLevel, TiffPacking};
pub use parts::{Part, Parts, PartsJob, export_parts, part_names};
pub use resize::Resize;
pub use save_as::{SaveKind, SaveTarget, save_target, would_lose};

use std::io::Write;
use std::path::Path;

use crate::doc::Document;

/// A loaded document plus anything that could not be carried over.
#[derive(Debug)]
pub struct Loaded {
    pub doc: Document,
    pub warnings: Vec<String>,
    /// The document as it was saved, when opening it changed what its colors
    /// are stored as. One undo goes back to it.
    pub before: Option<Box<Document>>,
}

impl Loaded {
    pub fn new(doc: Document, warnings: Vec<String>) -> Self {
        Self {
            doc,
            warnings,
            before: None,
        }
    }
}

/// Lower-case file extension, or an empty string.
pub fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

/// The project extension Photogon writes.
pub const PROJECT_EXTENSION: &str = "photogon";

/// The extension 0.1.0 used, when the program had another name. Such files
/// still open, and still save in place.
pub const OLD_PROJECT_EXTENSION: &str = "lamina";

/// True for a project file, whichever extension it carries.
pub fn is_project(path: &Path) -> bool {
    let ext = extension(path);
    ext == PROJECT_EXTENSION || ext == OLD_PROJECT_EXTENSION
}

/// Choices for files that can be opened in more than one way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ImportOptions {
    /// Read the file as this kind (an ending, such as "psd") whatever its
    /// name says.
    pub kind: Option<&'static str>,
    pub svg: svg::Options,
    pub pdf: pdf::Options,
    pub raw: raw::Settings,
}

/// What a file that needs a choice holds, found without opening it.
#[derive(Clone, Debug, PartialEq)]
pub enum Probe {
    /// An SVG and the size it asks for, in pixels.
    Svg { width: f32, height: f32 },
    /// A PDF and the size of each page, in points.
    Pdf { pages: Vec<(f32, f32)> },
}

/// True for files that ask how they should be opened (SVG and PDF).
pub fn asks_how_to_open(path: &Path) -> bool {
    matches!(extension(path).as_str(), "svg" | "svgz" | "pdf")
}

/// Looks inside a file that asks how it should be opened (SVG and PDF), or
/// returns `None` for any other file.
pub fn probe(path: &Path) -> Result<Option<Probe>, IoError> {
    Ok(match extension(path).as_str() {
        "svg" | "svgz" => {
            let (width, height) = svg::natural_size(&std::fs::read(path)?)?;
            Some(Probe::Svg { width, height })
        }
        "pdf" => Some(Probe::Pdf {
            pages: pdf::page_sizes(&std::fs::read(path)?)?,
        }),
        _ => None,
    })
}

/// Opens any supported file, chosen by extension, with the usual choices.
pub fn open(path: &Path) -> Result<Loaded, IoError> {
    open_with(path, &ImportOptions::default())
}

/// Opens any supported file, chosen by extension.
pub fn open_with(path: &Path, options: &ImportOptions) -> Result<Loaded, IoError> {
    let ending = options.kind.map_or_else(|| extension(path), str::to_owned);
    let mut flat = match ending.as_str() {
        "photogon" | "lamina" => return project::load(path),
        "psd" | "psb" => return psd::load(path),
        "svg" | "svgz" => return svg::load(path, options.svg),
        "pdf" => return pdf::load(path, options.pdf),
        "avif" => avif::load(path)?,
        ext if raw::is_raw(ext) => raw::load(path, options.raw)?,
        // Told by its first bytes, not by its name.
        "picture" => return import::image_bytes(std::fs::read(path)?, path),
        _ => return import::image_file(path),
    };
    // A flat picture opens as a Background, or as "Layer 0" if it has
    // transparency, as in Photoshop.
    flat.doc.name_opened();
    Ok(flat)
}

/// Opens a file held in memory, told by its first bytes or else by its name.
/// Used for the files inside smart objects.
pub(crate) fn from_bytes(bytes: &[u8], name: &str) -> Result<Loaded, IoError> {
    let path = Path::new(name);
    if bytes.starts_with(b"8BPS") {
        return psd::from_bytes(bytes);
    }
    if bytes.starts_with(b"%PDF") {
        return pdf::from_bytes(bytes, path, ImportOptions::default().pdf);
    }
    if matches!(extension(path).as_str(), "svg" | "svgz") {
        return svg::from_bytes(bytes, path, None, ImportOptions::default().svg);
    }
    import::image_bytes(bytes.to_vec(), path)
}

/// Saves a layered document as `.photogon`, `.psd` or `.psb` (a project that was
/// opened from an old `.lamina` file may be saved back to it).
pub fn save(doc: &Document, path: &Path) -> Result<Vec<String>, IoError> {
    match extension(path).as_str() {
        "photogon" | "lamina" => project::save(doc, path),
        "psd" | "psb" => psd::save(doc, path),
        other => Err(IoError::Unsupported(format!(
            "layers cannot be saved as .{other}; use Export for flat images"
        ))),
    }
}

/// Writes through a temporary file so a failed save never damages the target.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), IoError> {
    let mut name = path
        .file_name()
        .ok_or_else(|| IoError::Unsupported("the path has no file name".into()))?
        .to_owned();
    name.push(".photogon-tmp");
    let temp = path.with_file_name(name);
    let result = std::fs::File::create(&temp)
        .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&temp, path));
    if result.is_err() {
        // Best effort: the original error is what the user needs to see.
        let _ = std::fs::remove_file(&temp);
    }
    Ok(result?)
}
