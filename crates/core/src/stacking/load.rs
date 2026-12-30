//! Several files as the layers of one document, and one picture made from
//! all of them.

use std::path::{Path, PathBuf};

use rayon::prelude::*;

use crate::composite::render_look;
use crate::depth::Px;
use crate::doc::{Document, Layer, LayerId};
use crate::geom::IRect;
use crate::io::{self, IoError};
use crate::mode::ColorMode;
use crate::tile::Pixels;

/// How the pictures of a stack become one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StackMode {
    /// As they lie on top of each other.
    #[default]
    None,
    /// The average: less noise.
    Mean,
    /// The middle value: takes out what is only in some of the pictures.
    Median,
    Maximum,
    Minimum,
    /// The largest value less the smallest: what changed.
    Range,
}

impl StackMode {
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::None, "None"),
        (Self::Maximum, "Maximum"),
        (Self::Mean, "Mean"),
        (Self::Median, "Median"),
        (Self::Minimum, "Minimum"),
        (Self::Range, "Range"),
    ];

    fn of(self, values: &mut [f32]) -> f32 {
        let n = values.len();
        let largest = |v: &[f32]| v.iter().copied().fold(f32::MIN, f32::max);
        let smallest = |v: &[f32]| v.iter().copied().fold(f32::MAX, f32::min);
        match self {
            Self::None => values.last().copied().unwrap_or(0.0),
            Self::Mean => values.iter().sum::<f32>() / n as f32,
            Self::Median => {
                values.sort_by(f32::total_cmp);
                (values[(n - 1) / 2] + values[n / 2]) / 2.0
            }
            Self::Maximum => largest(values),
            Self::Minimum => smallest(values),
            Self::Range => largest(values) - smallest(values),
        }
    }
}

/// Reads `files` into the layers of one document, the first on top, each
/// named after its file. Files with layers go in flat. The second value names
/// what could not be read.
pub fn load_stack(files: &[PathBuf]) -> Result<(Document, Vec<String>), IoError> {
    let mut notes = Vec::new();
    let mut read = Vec::new();
    let mut failed = None;
    for path in files {
        match io::open(path) {
            Ok(loaded) => read.push((name(path), loaded.doc)),
            Err(e) => {
                notes.push(format!("{}: {e}", name(path)));
                failed = Some(e);
            }
        }
    }
    match combine(&read) {
        Some(doc) => Ok((doc, notes)),
        None => Err(failed.unwrap_or(IoError::Unsupported("no pictures were chosen".into()))),
    }
}

fn name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| "Layer".into(), |n| n.to_string_lossy().into_owned())
}

/// Pictures as the layers of one document that is as large as the largest of
/// them, the first on top.
pub fn combine(pictures: &[(String, Document)]) -> Option<Document> {
    let first = &pictures.first()?.1;
    let (w, h) = pictures
        .iter()
        .fold((1, 1), |(w, h), (_, d)| (w.max(d.width), h.max(d.height)));
    let mut out = Document::empty(w, h);
    out.info = first.info.clone();
    // Pictures of several kinds meet in RGB.
    if pictures.iter().any(|(_, d)| d.info.mode != first.info.mode) {
        out.info.mode = ColorMode::Rgb;
    }
    let deepest = pictures.iter().map(|(_, d)| d.depth);
    out.depth = deepest.max_by_key(|d| d.bits())?;
    for (name, doc) in pictures.iter().rev() {
        let area = doc.canvas();
        let mut layer = Layer::raster(out.allocate_id(), name.clone());
        layer.pixels = out.drawn_from(doc, area);
        out.insert_top(layer);
    }
    Some(out)
}

/// Turns the layers into one smart object that shows them the way `mode`
/// says. Its original is the finished picture: the layers are not kept in it.
pub fn into_one(doc: &mut Document, ids: &[LayerId], mode: StackMode, name: &str) -> bool {
    let canvas = doc.canvas();
    let mut pixels = Pixels::new(doc.depth);
    const TALL: i32 = 64;
    for top in (0..canvas.h).step_by(TALL as usize) {
        let rect = IRect::new(0, top, canvas.w, TALL.min(canvas.h - top));
        let data: Vec<Px> = if mode == StackMode::None {
            render_look(doc, rect)
        } else {
            let layers: Vec<Vec<Px>> = ids
                .iter()
                .filter_map(|&id| Some(doc.layer_shown(doc.layer(id)?, rect)))
                .collect();
            let count = rect.w as usize * rect.h as usize;
            (0..count)
                .into_par_iter()
                .map(|i| across(&layers, i, mode))
                .collect()
        };
        pixels.write_rect(rect, &data);
    }
    let mut made = Layer::raster(doc.allocate_id(), name);
    made.pixels = doc.adopt(pixels);
    let made = doc.insert_top(made);
    for &id in ids {
        doc.remove(id);
    }
    doc.active = Some(made);
    doc.convert_to_smart(made)
}

/// One pixel from the same pixel of every layer that has something there.
fn across(layers: &[Vec<Px>], i: usize, mode: StackMode) -> Px {
    let here: Vec<Px> = layers.iter().map(|l| l[i]).filter(|p| p[3] > 0.0).collect();
    if here.is_empty() {
        return [0.0; 4];
    }
    let mut out = [0.0; 4];
    for (c, v) in out.iter_mut().enumerate().take(3) {
        let mut values: Vec<f32> = here.iter().map(|p| p[c]).collect();
        *v = mode.of(&mut values);
    }
    out[3] = here.iter().map(|p| p[3]).fold(0.0, f32::max);
    out
}
