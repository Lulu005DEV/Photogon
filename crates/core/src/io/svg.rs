//! SVG import, drawn by `resvg` (pure Rust).
//!
//! The file is drawn once, at the size asked for, into a one-layer document.
//! Nothing stays vector. Text uses the fonts installed on the computer.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::LazyLock;

use image::{DynamicImage, RgbaImage};
use resvg::usvg::{self, FontResolver, FontdbResolver, Resolvers};
use tiny_skia::{Pixmap, Transform};

use super::{IoError, Loaded, decode};
use crate::doc::MAX_EDGE;

/// Largest picture drawn, in pixels, so a huge request cannot use all memory.
pub const MAX_PIXELS: u64 = 100_000_000;

/// What to draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Width of the picture in pixels; the height follows. `None` is the size
    /// the file asks for, at 96 pixels to the inch.
    pub width: Option<u32>,
}

/// System fonts are read once, the first time an SVG with text is drawn.
static FONTS: LazyLock<FontdbResolver> = LazyLock::new(FontdbResolver::system);

fn parse(data: &[u8], dir: Option<&Path>, fonts: &dyn FontResolver) -> Result<usvg::Tree, IoError> {
    let options = usvg::Options {
        resources_dir: dir.map(Path::to_path_buf),
        ..usvg::Options::default()
    };
    let resolvers = Resolvers {
        font: fonts,
        ..Resolvers::default()
    };
    usvg::Tree::from_data(data, &options, &resolvers)
        .map_err(|e| IoError::Unsupported(format!("the SVG could not be read: {e}")))
}

/// The size the file asks for, in pixels.
pub fn natural_size(data: &[u8]) -> Result<(f32, f32), IoError> {
    let tree = parse(data, None, &*FONTS)?;
    Ok((tree.size().width(), tree.size().height()))
}

/// Draws the SVG in `data`. `dir` is where linked pictures are looked for.
pub fn render(data: &[u8], dir: Option<&Path>, options: Options) -> Result<RgbaImage, IoError> {
    render_with_fonts(data, dir, options, &*FONTS)
}

/// As `render`, with the fonts it may use given (the tests use this).
pub fn render_with_fonts(
    data: &[u8],
    dir: Option<&Path>,
    options: Options,
    fonts: &dyn FontResolver,
) -> Result<RgbaImage, IoError> {
    // A bug in the drawing code on an odd file must not take the program down.
    catch_unwind(AssertUnwindSafe(|| draw(data, dir, options, fonts)))
        .map_err(|_| IoError::Unsupported("the SVG could not be drawn".into()))?
}

fn draw(
    data: &[u8],
    dir: Option<&Path>,
    options: Options,
    fonts: &dyn FontResolver,
) -> Result<RgbaImage, IoError> {
    let tree = parse(data, dir, fonts)?;
    let (nw, nh) = (tree.size().width(), tree.size().height());
    let width = options
        .width
        .unwrap_or_else(|| nw.round().max(1.0) as u32)
        .max(1);
    let scale = width as f32 / nw;
    let height = (nh * scale).round().max(1.0) as u32;
    if width > MAX_EDGE || height > MAX_EDGE || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(IoError::Unsupported(format!(
            "the picture would be {width}×{height}; the largest allowed is {MAX_EDGE} on a side \
             and {} megapixels",
            MAX_PIXELS / 1_000_000
        )));
    }
    let mut pixmap = Pixmap::new(width, height)
        .ok_or_else(|| IoError::Unsupported("the picture is too large to draw".into()))?;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let mut out = Vec::with_capacity(pixmap.data().len());
    for p in pixmap.pixels() {
        let c = p.demultiply();
        out.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    RgbaImage::from_raw(width, height, out)
        .ok_or_else(|| IoError::Unsupported("the picture could not be built".into()))
}

pub fn load(path: &Path, options: Options) -> Result<Loaded, IoError> {
    let folder = path.parent();
    from_bytes(&std::fs::read(path)?, path, folder, options)
}

/// An SVG held in memory, called after `path`. Pictures it links to are
/// looked for in `folder` only.
pub fn from_bytes(
    data: &[u8],
    path: &Path,
    folder: Option<&Path>,
    options: Options,
) -> Result<Loaded, IoError> {
    let image = render(data, folder, options)?;
    let name = path
        .file_stem()
        .map_or_else(|| "Layer 1".into(), |s| s.to_string_lossy().into_owned());
    let doc = decode::document(DynamicImage::ImageRgba8(image), &name, None);
    Ok(Loaded {
        before: None,
        doc,
        warnings: Vec::new(),
    })
}
