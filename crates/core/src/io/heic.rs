//! The photos of an iPhone: HEIC files. How they are packed is patented, so
//! Photogon has no reader of its own. A Mac has one, which the program `sips`
//! hands out; on Linux it is the tool of libheif, if that is installed. Both
//! write an ordinary picture, which is then opened like any other.
//! UNTESTED on a real Mac.

use std::ffi::{OsStr, OsString};
use std::io::{Error, ErrorKind};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::meta::exif;
use super::{IoError, Loaded, import};

/// The endings these photos have. What a file is, its first bytes say.
pub const EXTENSIONS: &[&str] = &["heic", "heif", "hif"];

/// Whether this computer may be able to open them.
pub const ON_THIS_SYSTEM: bool = !cfg!(windows);

/// A program that turns a HEIC file into an ordinary picture.
struct Converter {
    program: &'static str,
    /// The kind of picture it is asked for.
    ending: &'static str,
    arguments: fn(&OsStr, &OsStr) -> Vec<OsString>,
}

/// In the order they are tried. TIFF keeps the most of what a photo says
/// about itself.
const CONVERTERS: &[Converter] = if cfg!(target_os = "macos") {
    &[
        Converter {
            program: "/usr/bin/sips",
            ending: "tiff",
            arguments: |from, to| sips("tiff", from, to),
        },
        Converter {
            program: "/usr/bin/sips",
            ending: "png",
            arguments: |from, to| sips("png", from, to),
        },
    ]
} else if cfg!(target_os = "linux") {
    &[
        Converter {
            program: "heif-dec",
            ending: "png",
            arguments: |from, to| vec![from.into(), to.into()],
        },
        Converter {
            program: "heif-convert",
            ending: "png",
            arguments: |from, to| vec![from.into(), to.into()],
        },
    ]
} else {
    &[]
};

fn sips(kind: &str, from: &OsStr, to: &OsStr) -> Vec<OsString> {
    let [set, format, out] = ["-s", "format", "--out"].map(OsString::from);
    vec![set, format, kind.into(), from.into(), out, to.into()]
}

const MISSING: &str = if cfg!(windows) {
    "Photogon cannot open iPhone photos (HEIC) on Windows, because how they are packed is \
     patented. Open the photo in the Photos app and save it as a JPEG. To have the iPhone take \
     JPEGs from now on: Settings > Camera > Formats > Most Compatible."
} else if cfg!(target_os = "macos") {
    "macOS could not be asked to open this iPhone photo (HEIC). Open it in Preview, choose \
     File > Export and save it as a JPEG or PNG."
} else {
    "Opening iPhone photos (HEIC) needs a small program that is not installed here. Its package \
     is called libheif-examples on Ubuntu and Debian, libheif-tools on Fedora and libheif on Arch."
};

/// Whether a file is such a photo, told by its first bytes: they name the
/// kinds of reader it is made for. AVIF files are built the same way.
pub fn is_heic(bytes: &[u8]) -> bool {
    let Some((head, rest)) = bytes.split_first_chunk::<8>() else {
        return false;
    };
    let length = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
    if &head[4..] != b"ftyp" || length < 16 {
        return false;
    }
    // The first name, four bytes of a version, and the other names.
    let names = &rest[..rest.len().min(length - 8).min(256)];
    let has = |wanted: &[&[u8; 4]]| {
        let mut all = names.chunks_exact(4);
        all.any(|name| wanted.iter().any(|w| name == w.as_slice()))
    };
    let packed = [
        b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx", b"hevm", b"hevs",
    ];
    has(&packed) || (has(&[b"mif1", b"msf1"]) && !has(&[b"avif", b"avis"]))
}

/// Opens such a photo; `path` gives its name only.
pub fn open(bytes: &[u8], path: &Path) -> Result<Loaded, IoError> {
    open_with(CONVERTERS, bytes, path)
}

fn open_with(converters: &[Converter], bytes: &[u8], path: &Path) -> Result<Loaded, IoError> {
    let mut trouble = None;
    for converter in converters {
        match convert(converter, bytes) {
            Ok(picture) if is_heic(&picture) => {}
            Ok(picture) => match import::image_bytes(picture, path) {
                Ok(mut loaded) => {
                    keep_details(&mut loaded, bytes);
                    return Ok(loaded);
                }
                Err(e) => trouble = Some(e.to_string()),
            },
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => trouble = Some(e.to_string()),
        }
    }
    Err(IoError::Unsupported(match trouble {
        Some(why) => format!("the iPhone photo (HEIC) could not be read: {why}"),
        None => MISSING.into(),
    }))
}

/// What the camera noted in the photo, whether or not it came through the
/// detour. The container can be read without the patented part.
fn keep_details(loaded: &mut Loaded, photo: &[u8]) {
    let read = || heifer::read_metadata(photo).ok();
    let Some(found) = catch_unwind(AssertUnwindSafe(read)).ok().flatten() else {
        return;
    };
    let meta = Arc::make_mut(&mut loaded.doc.info.meta);
    if let Some(mut exif) = found.exif {
        // The picture has been turned by now.
        exif::reset_orientation(&mut exif);
        meta.exif = exif;
    }
    meta.xmp = found.xmp.unwrap_or_else(|| std::mem::take(&mut meta.xmp));
    meta.iptc = found.iptc.unwrap_or_else(|| std::mem::take(&mut meta.iptc));
}

/// A folder for two files, gone again when it is dropped.
struct Folder {
    at: PathBuf,
    files: [PathBuf; 2],
}

impl Folder {
    fn new(ending: &str) -> std::io::Result<Self> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut maker = std::fs::DirBuilder::new();
        // Nobody else on this computer needs to see the photo.
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut maker, 0o700);
        let mut tries = 0;
        let at = loop {
            let number = COUNT.fetch_add(1, Ordering::Relaxed);
            let name = format!("photogon-heic-{}-{number}", std::process::id());
            let at = std::env::temp_dir().join(name);
            match maker.create(&at) {
                Ok(()) => break at,
                // Left there by a Photogon that was ended in the middle.
                Err(e) if e.kind() == ErrorKind::AlreadyExists && tries < 50 => tries += 1,
                Err(e) => return Err(e),
            }
        };
        let files = [at.join("photo.heic"), at.join(format!("picture.{ending}"))];
        Ok(Self { at, files })
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // What cannot be removed is left to the system, which empties this place.
        for file in &self.files {
            let _ = std::fs::remove_file(file);
        }
        let _ = std::fs::remove_dir(&self.at);
    }
}

/// The photo as the converter writes it. `NotFound` means that there is no
/// such program.
fn convert(converter: &Converter, bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let folder = Folder::new(converter.ending).map_err(|e| Error::other(e.to_string()))?;
    let [from, to] = &folder.files;
    std::fs::write(from, bytes).map_err(|e| Error::other(e.to_string()))?;
    let done = Command::new(converter.program)
        .args((converter.arguments)(from.as_os_str(), to.as_os_str()))
        .stdin(Stdio::null())
        .output()?;
    // `sips` can report success and write nothing, so the file counts.
    match std::fs::read(to) {
        Ok(picture) if !picture.is_empty() => Ok(picture),
        _ => {
            let said = [&done.stderr[..], &done.stdout[..]].map(String::from_utf8_lossy);
            let first = said.iter().flat_map(|s| s.lines()).map(str::trim);
            let why = first.into_iter().find(|l| !l.is_empty()).unwrap_or("");
            Err(Error::other(if why.is_empty() {
                "it may be damaged".to_owned()
            } else {
                why.replace(&*folder.at.to_string_lossy(), "")
            }))
        }
    }
}

#[cfg(test)]
#[path = "heic_tests.rs"]
mod tests;
