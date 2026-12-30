//! Print resolution, metadata and profile inside a project file.

use std::io::{Read, Seek, Write};
use std::sync::Arc;

use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::doc::{DEFAULT_DPI, DocInfo, Metadata};
use crate::io::IoError;
use crate::mode::ModeSpec;

const EXIF: &str = "info/exif.bin";
const XMP: &str = "info/xmp.xml";
const IPTC: &str = "info/iptc.bin";
const ICC: &str = "info/profile.icc";

pub fn default_dpi() -> f32 {
    DEFAULT_DPI
}

pub fn default_mode() -> ModeSpec {
    ModeSpec::Rgb
}

/// Writes the blocks that exist; the resolution lives in the manifest.
pub fn write<W: Write + Seek>(
    zip: &mut ZipWriter<W>,
    options: SimpleFileOptions,
    info: &DocInfo,
) -> Result<(), IoError> {
    let blocks = [
        (EXIF, &info.meta.exif),
        (XMP, &info.meta.xmp),
        (IPTC, &info.meta.iptc),
    ];
    for (name, bytes) in blocks {
        if !bytes.is_empty() {
            zip.start_file(name, options)?;
            zip.write_all(bytes)?;
        }
    }
    if let Some(icc) = &info.icc {
        zip.start_file(ICC, options)?;
        zip.write_all(icc)?;
    }
    Ok(())
}

pub fn read<R: Read + Seek>(zip: &mut ZipArchive<R>, dpi: f32) -> Result<DocInfo, IoError> {
    let meta = Metadata {
        exif: optional(zip, EXIF)?,
        xmp: optional(zip, XMP)?,
        iptc: optional(zip, IPTC)?,
    };
    let icc = optional(zip, ICC)?;
    Ok(DocInfo {
        dpi: DocInfo::clean_dpi(dpi),
        meta: Arc::new(meta),
        icc: (!icc.is_empty()).then(|| Arc::new(icc)),
        ..DocInfo::default()
    })
}

fn optional<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str) -> Result<Vec<u8>, IoError> {
    let mut bytes = Vec::new();
    match zip.by_name(name) {
        Ok(file) => {
            file.take(256 << 20).read_to_end(&mut bytes)?;
        }
        Err(ZipError::FileNotFound) => {}
        Err(other) => return Err(other.into()),
    }
    Ok(bytes)
}
