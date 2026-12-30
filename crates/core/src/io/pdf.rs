//! PDF import (BASIC), drawn by `hayro`, a pure-Rust PDF rasteriser.
//!
//! Every page is drawn onto white paper at the resolution asked for and becomes
//! a layer. Simple documents come out well; the drawing is not Acrobat's, and
//! some transparency, font and colour-space cases differ. Nothing stays text
//! or vector, and links, forms and annotations are not kept.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};

use super::layered::{self, Picture, Samples};
use super::svg::MAX_PIXELS;
use super::{IoError, Loaded};
use crate::depth::Depth;
use crate::doc::MAX_FRAMES;
use crate::doc::{DocInfo, MAX_EDGE};

/// Which pages to open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pages {
    /// One page, counting from 0.
    One(usize),
    /// Every page, a layer each.
    All,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    /// Pixels to the inch. A PDF page is measured in 72nds of an inch.
    pub dpi: f32,
    pub pages: Pages,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            dpi: 150.0,
            pages: Pages::One(0),
        }
    }
}

fn open(data: &[u8]) -> Result<Pdf, IoError> {
    Pdf::new(data.to_vec()).map_err(|e| {
        IoError::Unsupported(match e {
            hayro::hayro_syntax::LoadPdfError::Decryption(_) => {
                "the PDF is protected by a password, which cannot be asked for here".into()
            }
            hayro::hayro_syntax::LoadPdfError::Invalid => {
                "the PDF could not be read (it may be damaged)".into()
            }
        })
    })
}

/// The size of every page in points (72nds of an inch), as it is shown.
pub fn page_sizes(data: &[u8]) -> Result<Vec<(f32, f32)>, IoError> {
    catch_unwind(AssertUnwindSafe(|| {
        let pdf = open(data)?;
        Ok(pdf.pages().iter().map(|p| p.render_dimensions()).collect())
    }))
    .map_err(|_| IoError::Unsupported("the PDF could not be read".into()))?
}

/// Draws the chosen pages. A page that is too large is an error and not a
/// smaller picture.
pub fn render(data: &[u8], options: Options) -> Result<Vec<Picture>, IoError> {
    catch_unwind(AssertUnwindSafe(|| draw(data, options)))
        .map_err(|_| IoError::Unsupported("the PDF could not be drawn".into()))?
}

fn draw(data: &[u8], options: Options) -> Result<Vec<Picture>, IoError> {
    let pdf = open(data)?;
    let pages = pdf.pages();
    let range = match options.pages {
        Pages::All => 0..pages.len().min(MAX_FRAMES),
        Pages::One(n) if n < pages.len() => n..n + 1,
        Pages::One(n) => {
            return Err(IoError::Unsupported(format!(
                "the PDF has {} pages; there is no page {}",
                pages.len(),
                n + 1
            )));
        }
    };
    let scale = options.dpi.clamp(10.0, 1200.0) / 72.0;
    let cache = RenderCache::new();
    let interpreter = InterpreterSettings::default();
    let render_settings = RenderSettings::default();
    let settings = PixmapSettings {
        x_scale: scale,
        y_scale: scale,
        bg_color: WHITE,
    };
    let mut total = 0u64;
    let mut out = Vec::new();
    for n in range {
        let page = &pages[n];
        let (pw, ph) = page.render_dimensions();
        let (w, h) = ((pw * scale) as u32, (ph * scale) as u32);
        total += u64::from(w) * u64::from(h);
        if w == 0 || h == 0 || w > MAX_EDGE.min(65_535) || h > MAX_EDGE.min(65_535) {
            return Err(IoError::Unsupported(format!(
                "page {} would be {w}×{h} pixels at {} dpi; lower the resolution",
                n + 1,
                options.dpi
            )));
        }
        if total > MAX_PIXELS {
            return Err(IoError::Unsupported(format!(
                "the pages would use more than {} megapixels at {} dpi; lower the resolution \
                 or open fewer pages",
                MAX_PIXELS / 1_000_000,
                options.dpi
            )));
        }
        let pixmap = hayro::render(page, &cache, &interpreter, &render_settings, &settings);
        out.push(Picture {
            name: format!("Page {}", n + 1),
            width: u32::from(pixmap.width()),
            height: u32::from(pixmap.height()),
            samples: Samples::Eight(straight(pixmap.data_as_u8_slice())),
            at: (0, 0),
            delay_ms: 0,
        });
    }
    Ok(out)
}

/// Premultiplied pixels as straight ones.
fn straight(premultiplied: &[u8]) -> Vec<u8> {
    let mut out = premultiplied.to_vec();
    for p in out.chunks_exact_mut(4) {
        let a = u32::from(p[3]);
        if a != 0 && a != 255 {
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    out
}

pub fn load(path: &Path, options: Options) -> Result<Loaded, IoError> {
    from_bytes(&std::fs::read(path)?, path, options)
}

/// A PDF held in memory; a single page is called after `path`.
pub fn from_bytes(data: &[u8], path: &Path, options: Options) -> Result<Loaded, IoError> {
    let mut pictures = render(data, options)?;
    if let (Pages::One(_), [only]) = (options.pages, pictures.as_mut_slice()) {
        only.name = path
            .file_stem()
            .map_or_else(|| "Page 1".into(), |s| s.to_string_lossy().into_owned());
    }
    let stack = layered::stack(pictures, Depth::Eight)
        .ok_or_else(|| IoError::Unsupported("the PDF has no pages".into()))?;
    let mut doc = stack.doc;
    doc.info = DocInfo {
        dpi: DocInfo::clean_dpi(options.dpi),
        ..DocInfo::default()
    };
    Ok(Loaded {
        before: None,
        doc,
        warnings: Vec::new(),
    })
}
