//! Camera RAW files. The sensor values are read by `rawler` (LGPL-2.1, behind
//! the `raw` feature); everything after that is Photogon's own: `demosaic`,
//! `recover`, `develop`, and then the settings of the Camera Raw window
//! (`crate::develop`). Colors, tone and sharpness will differ from what Camera
//! Raw, Lightroom or the camera itself makes of the same file.

mod demosaic;
mod develop;
mod matrix;
mod mosaic;
mod recover;

use std::path::Path;
use std::sync::Arc;

use image::DynamicImage;

pub use develop::{Photo, photo};
pub use mosaic::Mosaic;

use super::{IoError, Loaded, decode};
use crate::develop::{Develop, Plan, Repaired, Source};

/// File extensions opened as camera RAW.
pub const EXTENSIONS: &[&str] = &[
    "nef", "nrw", "cr2", "cr3", "crw", "arw", "srf", "sr2", "dng", "orf", "rw2", "raf", "pef",
    "srw", "mrw", "mef", "mos", "3fr", "kdc", "dcr", "erf", "iiq", "rwl", "ari", "x3f",
];

/// True for a camera RAW file name extension.
pub fn is_raw(extension: &str) -> bool {
    EXTENSIONS.contains(&extension)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Develops the picture: brighter, with contrast, or as the `.xmp` file
    /// beside it says. Off: the plain values.
    pub auto_brighten: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_brighten: true,
        }
    }
}

#[cfg(feature = "raw")]
pub use read::read;
#[cfg(feature = "raw")]
mod read;

/// Without the `raw` feature there is no decoder.
#[cfg(not(feature = "raw"))]
pub fn read(_path: &Path, _brighten: bool) -> Result<Photo, IoError> {
    Err(IoError::Unsupported(
        "this build of Photogon was made without camera RAW support".into(),
    ))
}

/// The source the way an EXIF orientation says it is meant.
fn turned(s: Source, way: u8) -> Source {
    if !(2..=8).contains(&way) {
        return s;
    }
    let (w, h) = s.size();
    let from = &s.levels[0].px;
    let (tw, th) = if way >= 5 { (h, w) } else { (w, h) };
    let mut px = Vec::with_capacity(w * h);
    for y in 0..th {
        for x in 0..tw {
            let (sx, sy) = match way {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            px.push(from[sy * w + sx]);
        }
    }
    let mut out = Source::new(tw, th, px);
    (out.as_shot, out.gain) = (s.as_shot, s.gain);
    out
}

/// The finished picture as a document with 16 bits.
pub fn document(
    source: &Arc<Source>,
    d: &Develop,
    plain: bool,
    name: &str,
) -> Result<crate::Document, IoError> {
    let block = if plain {
        plain_block(source)
    } else {
        Plan::new(source, d, &mut Repaired::default()).whole()
    };
    let (w, h) = (block.w as u32, block.h as u32);
    let sixteen = |v: f32| (v.clamp(0.0, 1.0) * 65535.0 + 0.5) as u16;
    let data = block.px.iter().flat_map(|p| p.map(sixteen)).collect();
    let image = image::ImageBuffer::from_raw(w, h, data)
        .map(DynamicImage::ImageRgba16)
        .ok_or_else(|| IoError::Unsupported("the picture could not be built".into()))?;
    Ok(decode::document(image, name, None))
}

fn plain_block(s: &Source) -> crate::develop::Block {
    use crate::develop::{encode, times};
    use rayon::prelude::*;
    let (w, h) = s.size();
    let mut out = crate::develop::Block::new(w, h);
    out.px.par_iter_mut().enumerate().for_each(|(i, p)| {
        let c = s.levels[0].get((i % w) as i64, (i / w) as i64);
        let c = times(&crate::develop::TO_SRGB, [c[0], c[1], c[2]]);
        let c = c.map(|v| encode(v.clamp(0.0, 1.0)));
        *p = [c[0], c[1], c[2], 1.0];
    });
    out
}

pub fn load(path: &Path, settings: Settings) -> Result<Loaded, IoError> {
    let photo = read(path, settings.auto_brighten)?;
    let d = crate::develop::beside(path).unwrap_or_else(Develop::raw);
    let name = path
        .file_stem()
        .map_or_else(|| "Layer 1".into(), |s| s.to_string_lossy().into_owned());
    let doc = document(&Arc::new(photo.source), &d, !settings.auto_brighten, &name)?;
    Ok(Loaded {
        before: None,
        doc,
        warnings: photo.notes,
    })
}
