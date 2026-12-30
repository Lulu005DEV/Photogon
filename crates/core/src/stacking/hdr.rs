//! Merge to HDR Pro: pictures of one scene with different exposures as one
//! with all of its light, 32 bits per channel. How the camera turned light
//! into numbers is worked out from the pictures themselves (Debevec and Malik,
//! "Recovering High Dynamic Range Radiance Maps from Photographs", 1997).

use super::hdr_curve::{calm, curves, guessed, places, straight};
use super::hdr_mix::Job;
use std::path::{Path, PathBuf};

use super::align::{Projection, auto_align};
use super::load::combine;
use crate::depth::Depth;
use crate::doc::{Document, Layer, LayerId};
use crate::io::{self, IoError, meta, raw};
use crate::text::FontLibrary;

/// One of the pictures.
#[derive(Clone)]
pub struct Shot {
    pub name: String,
    pub doc: Document,
    /// How much light it was given, in any unit. `None`: not known.
    pub light: Option<f64>,
    /// Its numbers are light itself, coded as sRGB, and not a camera's idea of
    /// a good picture.
    pub straight: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HdrMerge {
    pub align: bool,
    /// What moved is taken from one picture only.
    pub ghosts: bool,
    /// Which one that is; `None` for the one that shows most.
    pub base: Option<usize>,
}

impl Default for HdrMerge {
    fn default() -> Self {
        Self {
            align: true,
            ghosts: false,
            base: None,
        }
    }
}

/// Reads the pictures. The second value names what could not be read.
pub fn shots(files: &[PathBuf]) -> (Vec<Shot>, Vec<String>) {
    let (mut out, mut notes) = (Vec::new(), Vec::new());
    for path in files {
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        match shot(path, &name) {
            Ok(s) => out.push(s),
            Err(e) => notes.push(format!("{name}: {e}")),
        }
    }
    (out, notes)
}

fn shot(path: &Path, name: &str) -> Result<Shot, IoError> {
    let ending = path.extension().map(|e| e.to_string_lossy().to_lowercase());
    if ending.is_some_and(|e| raw::is_raw(&e)) {
        let photo = raw::read(path, false)?;
        let light = photo.exposure;
        let start = crate::develop::Develop::default();
        let doc = raw::document(&photo.source.into(), &start, true, name)?;
        return Ok(Shot {
            name: name.into(),
            doc,
            light,
            straight: true,
        });
    }
    let mut doc = io::open(path)?.doc;
    let straight = doc.depth == Depth::Float;
    doc.leave_light(Depth::Float);
    Ok(Shot {
        name: name.into(),
        light: meta::exif::exposure(&doc.info.meta.exif),
        straight,
        doc,
    })
}

/// Merges the pictures. `None` for fewer than two. The notes are for the
/// person.
pub fn merge_hdr(
    shots: &[Shot],
    how: &HdrMerge,
    fonts: &mut FontLibrary,
) -> Option<(Document, Vec<String>)> {
    if shots.len() < 2 {
        return None;
    }
    let mut notes = Vec::new();
    let mut order: Vec<usize> = (0..shots.len()).collect();
    let known = shots.iter().all(|s| s.light.is_some());
    if known {
        order.sort_by(|a, b| {
            let l = |i: &usize| shots[*i].light.unwrap_or(1.0);
            l(a).total_cmp(&l(b))
        });
    } else {
        // The darker one was given less light.
        let mean = |i: usize| {
            let d = &shots[i].doc;
            let step = (d.width.max(d.height) / 60).max(1) as i32;
            let px = crate::composite::render(d, d.canvas());
            let w = d.width as usize;
            let some = px
                .iter()
                .enumerate()
                .filter(|(i, _)| (i % w) as i32 % step == 0 && (i / w) as i32 % step == 0);
            some.map(|(_, p)| p[1]).sum::<f32>()
        };
        let means: Vec<f32> = (0..shots.len()).map(mean).collect();
        order.sort_by(|a, b| means[*a].total_cmp(&means[*b]));
        notes.push(
            "Not every file says how it was exposed, so that was worked out from the pictures."
                .into(),
        );
    }
    let pictures: Vec<(String, Document)> = order
        .iter()
        .map(|i| (shots[*i].name.clone(), shots[*i].doc.clone()))
        .collect();
    let mut doc = combine(&pictures)?;
    // The first picture is on top, which is last in the list.
    let ids: Vec<LayerId> = doc.root().iter().rev().copied().collect();
    let middle = ids.len() / 2;
    let base = how
        .base
        .and_then(|b| order.iter().position(|i| *i == b))
        .unwrap_or_else(|| most_shown(&doc, &ids).unwrap_or(middle));
    if how.align {
        if let Some(l) = doc.layer_mut(ids[base]) {
            l.props.locks.position = true;
        }
        match auto_align(&mut doc, &ids, Projection::Auto, fonts) {
            Ok(left) => notes.extend(
                left.iter()
                    .map(|n| format!("{n} could not be aligned with the others.")),
            ),
            Err(e) => notes.push(e.to_string()),
        }
    }
    let rect = doc.layer(ids[base])?.pixel_bounds();
    let light: Vec<f64> = if known {
        order
            .iter()
            .map(|i| shots[*i].light.unwrap_or(1.0).ln())
            .collect()
    } else {
        guessed(&doc, &ids, rect)
    };
    let spread = light.iter().copied().fold(f64::MIN, f64::max)
        - light.iter().copied().fold(f64::MAX, f64::min);
    if spread < 0.1 {
        notes
            .push("The pictures have the same exposure, so there is no more light in them.".into());
    }
    let plain = shots.iter().all(|s| s.straight);
    let curves = if plain || spread < 1.2 {
        straight()
    } else {
        curves(&doc, &ids, &light, rect).unwrap_or_else(straight)
    };
    let job = Job {
        doc: &doc,
        ids: &ids,
        light: light.iter().map(|l| *l as f32).collect(),
        curves,
        base,
        rect,
    };
    let moved = how.ghosts.then(|| job.ghosts());
    let pixels = job.merged(moved.as_deref());
    let mut out = Document::empty(rect.w as u32, rect.h as u32);
    out.info = doc.info.clone();
    out.depth = Depth::Float;
    let mut layer = Layer::raster(out.allocate_id(), "HDR");
    layer.pixels = pixels;
    let id = out.insert_top(layer);
    out.active = Some(id);
    Some((out, notes))
}

/// The picture that has the fewest pixels at the ends.
fn most_shown(doc: &Document, ids: &[LayerId]) -> Option<usize> {
    let at = places(doc.canvas());
    let good = |id: &LayerId| {
        let seen = at.iter().filter_map(|p| calm(doc, *id, *p));
        let fine = |c: &[f32; 3]| c.iter().all(|v| (0.06..0.94).contains(v));
        seen.filter(fine).count()
    };
    (0..ids.len()).max_by_key(|i| (good(&ids[*i]), usize::MAX - i.abs_diff(ids.len() / 2)))
}
