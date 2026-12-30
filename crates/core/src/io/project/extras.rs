//! Shared light, defined patterns and layer comps in the project file.

use std::io::{Read, Seek, Write};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::doc::Link;
use crate::doc::{Extras, LayerComp, Light, Marks, Source, Timeline, Variables};
use crate::fill::Pattern;
use crate::io::IoError;

#[derive(Serialize, Deserialize)]
pub struct PatternEntry {
    pub id: u32,
    pub name: String,
    pub w: u32,
    pub h: u32,
}

#[derive(Serialize, Deserialize)]
pub struct SourceEntry {
    pub id: u32,
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub pixels: super::planes::PlaneInfo,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<Link>,
    /// The layers inside are kept as a project of their own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub contents: bool,
}

fn inner_file(id: u32) -> String {
    format!("contents/{id}.photogon")
}

/// Source tiles share the layers' folder, far above any layer number.
const SOURCE_BASE: u64 = 1 << 48;

/// Version 4 and later. Older files have none of it and read as the default.
#[derive(Default, Serialize, Deserialize)]
pub struct ExtrasEntry {
    #[serde(default)]
    pub light: Option<Light>,
    #[serde(default)]
    pub comps: Vec<LayerComp>,
    #[serde(default)]
    pub next_comp: u32,
    #[serde(default)]
    pub next_pattern: u32,
    #[serde(default)]
    pub patterns: Vec<PatternEntry>,
    /// Originals of smart objects (version 4).
    #[serde(default)]
    pub sources: Vec<SourceEntry>,
    #[serde(default)]
    pub next_source: u32,
    /// Slices, samplers, ruler, notes and counts (version 5).
    #[serde(default)]
    pub marks: Marks,
    /// Variables and data sets (version 8).
    #[serde(default)]
    pub variables: Variables,
    /// The animation frames (version 8).
    #[serde(default)]
    pub timeline: Timeline,
    /// The planes of Vanishing Point (version 10).
    #[serde(default)]
    pub planes: Vec<crate::vanish::Planes>,
}

fn file(id: u32) -> String {
    format!("patterns/{id}.rgba")
}

pub fn write<W: Write + Seek>(
    zip: &mut ZipWriter<W>,
    options: SimpleFileOptions,
    extras: &Extras,
    unused: &[u32],
) -> Result<ExtrasEntry, IoError> {
    let mut sources = Vec::new();
    for s in extras.sources.iter().filter(|s| !unused.contains(&s.id)) {
        let key = SOURCE_BASE + u64::from(s.id);
        let pixels = super::planes::write_pixels(zip, options, key, &s.pixels)?;
        let (id, name, w, h) = (s.id, s.name.clone(), s.w, s.h);
        if let Some(inner) = &s.contents {
            zip.start_file(inner_file(id), options)?;
            zip.write_all(&super::to_bytes(inner)?)?;
        }
        sources.push(SourceEntry {
            id,
            name,
            w,
            h,
            pixels,
            link: s.link.clone(),
            contents: s.contents.is_some(),
        });
    }
    let mut patterns = Vec::new();
    for p in &extras.patterns {
        zip.start_file(file(p.id), options)?;
        zip.write_all(p.pixels.as_flattened())?;
        patterns.push(PatternEntry {
            id: p.id,
            name: p.name.clone(),
            w: p.w,
            h: p.h,
        });
    }
    Ok(ExtrasEntry {
        light: Some(extras.light),
        comps: extras.comps.clone(),
        next_comp: extras.next_comp,
        next_pattern: extras.next_pattern,
        patterns,
        sources,
        next_source: extras.next_source,
        marks: extras.marks.clone(),
        variables: extras.variables.clone(),
        timeline: extras.timeline.clone(),
        planes: extras.planes.clone(),
    })
}

fn inside<R: Read + Seek>(zip: &mut ZipArchive<R>, id: u32) -> Option<crate::doc::Document> {
    let mut bytes = Vec::new();
    zip.by_name(&inner_file(id))
        .ok()?
        .read_to_end(&mut bytes)
        .ok()?;
    super::from_bytes(&bytes).ok().map(|l| l.doc)
}

pub fn read<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    entry: ExtrasEntry,
) -> Result<Extras, IoError> {
    let mut patterns = Vec::new();
    for p in &entry.patterns {
        let mut bytes = Vec::new();
        zip.by_name(&file(p.id))?
            .take(u64::from(crate::fill::MAX_PATTERN).pow(2) * 4 + 1)
            .read_to_end(&mut bytes)?;
        let pixels = bytes.as_chunks::<4>().0.to_vec();
        match Pattern::new(p.id, &p.name, p.w, p.h, pixels) {
            Some(pattern) => patterns.push(pattern),
            None => {
                return Err(IoError::Unsupported(format!(
                    "the pattern \"{}\" in this project is damaged",
                    p.name
                )));
            }
        }
    }
    let mut sources = Vec::new();
    for s in &entry.sources {
        let key = SOURCE_BASE + u64::from(s.id);
        let pixels = super::planes::read_pixels(zip, key, &s.pixels)?;
        let (id, name, w, h) = (s.id, s.name.clone(), s.w, s.h);
        // A damaged inside costs the layers, not the picture.
        let contents = s.contents.then(|| inside(zip, id)).flatten().map(Arc::new);
        sources.push(Source {
            id,
            name,
            w,
            h,
            pixels,
            link: s.link.clone(),
            contents,
        });
    }
    let next_source = sources.iter().map(|s| s.id).max().unwrap_or(0);
    let next_id = patterns.iter().map(|p| p.id).max().unwrap_or(0);
    Ok(Extras {
        light: entry.light.unwrap_or_default(),
        patterns,
        sources,
        marks: entry.marks,
        variables: entry.variables,
        timeline: entry.timeline,
        planes: entry.planes,
        kept: None,
        next_source: entry.next_source.max(next_source),
        next_pattern: entry.next_pattern.max(next_id),
        next_comp: entry
            .next_comp
            .max(entry.comps.iter().map(|c| c.id + 1).max().unwrap_or(0)),
        comps: entry.comps,
    })
}
