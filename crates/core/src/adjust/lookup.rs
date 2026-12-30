//! Color Lookup: a 3D colour table read from a `.cube` or `.3dl` file.
//!
//! The file text is kept as it was, so the table can be saved with the
//! project and written to a Photoshop file unchanged.

use std::sync::{Arc, OnceLock};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::cms::link::Link;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LookupKind {
    Cube,
    ThreeDl,
    /// A color profile from one RGB to another, written as hexadecimal text.
    Link,
}

/// A parsed table: `size` points along each axis, red varying fastest.
#[derive(Debug, PartialEq)]
pub struct Table3d {
    pub size: usize,
    pub data: Vec<[f32; 3]>,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lookup {
    pub name: String,
    pub kind: LookupKind,
    /// The file's text.
    pub data: String,
    #[serde(skip)]
    parsed: OnceLock<Option<Arc<Table3d>>>,
}

impl PartialEq for Lookup {
    fn eq(&self, other: &Self) -> bool {
        (&self.name, self.kind, &self.data) == (&other.name, other.kind, &other.data)
    }
}

impl Lookup {
    pub fn new(name: &str, kind: LookupKind, data: String) -> Self {
        Self {
            name: name.to_owned(),
            kind,
            data,
            parsed: OnceLock::new(),
        }
    }

    /// A table that Photoshop keeps as a profile; `None` if it is of a kind
    /// that is not known.
    pub fn from_link(name: &str, profile: &[u8]) -> Option<Self> {
        let text = profile.iter().map(|b| format!("{b:02x}")).collect();
        let out = Self::new(name, LookupKind::Link, text);
        out.table().is_some().then_some(out)
    }

    /// That profile again.
    pub fn link(&self) -> Option<Vec<u8>> {
        (self.kind == LookupKind::Link).then(|| unhex(&self.data))?
    }

    /// Reads a `.cube` or `.3dl` file, refusing one that is not a usable table.
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let kind = match path.extension().and_then(|e| e.to_str()) {
            Some(e) if e.eq_ignore_ascii_case("cube") => LookupKind::Cube,
            Some(e) if e.eq_ignore_ascii_case("3dl") => LookupKind::ThreeDl,
            _ => return Err("only .cube and .3dl tables can be read".into()),
        };
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        parse(kind, &text)?;
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("table");
        Ok(Self::new(name, kind, text))
    }

    /// The table, parsed once; `None` when the text is not a usable table.
    pub fn table(&self) -> Option<Arc<Table3d>> {
        self.parsed
            .get_or_init(|| parse(self.kind, &self.data).ok().map(Arc::new))
            .clone()
    }
}

fn numbers(line: &str) -> Vec<f32> {
    line.split_whitespace()
        .map_while(|w| w.parse::<f32>().ok())
        .collect()
}

pub fn parse(kind: LookupKind, text: &str) -> Result<Table3d, String> {
    match kind {
        LookupKind::Cube => cube(text),
        LookupKind::ThreeDl => three_dl(text),
        LookupKind::Link => link(text),
    }
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digit = |b: &u8| char::from(*b).to_digit(16).map(|v| v as u8);
    let pairs = text.as_bytes().chunks_exact(2);
    pairs
        .map(|p| Some(digit(&p[0])? << 4 | digit(&p[1])?))
        .collect()
}

/// Works the profile out at more points than such tables have.
fn link(text: &str) -> Result<Table3d, String> {
    const SIDE: usize = 65;
    let link = unhex(text).and_then(|p| Link::parse(&p));
    let link = link.ok_or("this kind of profile cannot be used as a table")?;
    let at = |v: usize| v as f32 / (SIDE - 1) as f32;
    let color = |i: usize| link.color([i % SIDE, i / SIDE % SIDE, i / (SIDE * SIDE)].map(at));
    let data = (0..SIDE.pow(3)).into_par_iter().map(color).collect();
    finish(SIDE, data, [0.0; 3], [1.0; 3])
}

fn cube(text: &str) -> Result<Table3d, String> {
    let (mut size, mut min, mut max) = (0usize, [0.0; 3], [1.0; 3]);
    let mut data = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("LUT_3D_SIZE") => size = words.next().and_then(|w| w.parse().ok()).unwrap_or(0),
            Some("LUT_1D_SIZE") => return Err("1D tables are not supported".into()),
            Some("DOMAIN_MIN") => {
                min = numbers(&words.collect::<Vec<_>>().join(" "))
                    .try_into()
                    .unwrap_or(min)
            }
            Some("DOMAIN_MAX") => {
                max = numbers(&words.collect::<Vec<_>>().join(" "))
                    .try_into()
                    .unwrap_or(max)
            }
            Some(w) if w.parse::<f32>().is_ok() => {
                if let Ok(rgb) = <[f32; 3]>::try_from(numbers(line)) {
                    data.push(rgb);
                }
            }
            _ => {}
        }
    }
    finish(size, data, min, max)
}

fn three_dl(text: &str) -> Result<Table3d, String> {
    let rows: Vec<Vec<f32>> = text
        .lines()
        .map(numbers)
        .filter(|r| !r.is_empty())
        .collect();
    // A first row of many numbers lists the mesh points; the data rows have three.
    let data_rows = rows.iter().filter(|r| r.len() == 3);
    let peak = data_rows.clone().flatten().fold(1.0f32, |a, &b| a.max(b));
    let scale = [255.0, 1023.0, 4095.0, 65535.0]
        .into_iter()
        .find(|&m| m >= peak)
        .unwrap_or(65535.0);
    let size = (data_rows.clone().count() as f32).cbrt().round() as usize;
    // Blue varies fastest in these files; put red first.
    let rgb: Vec<[f32; 3]> = data_rows
        .map(|r| [r[0] / scale, r[1] / scale, r[2] / scale])
        .collect();
    let mut data = vec![[0.0; 3]; rgb.len()];
    if size.pow(3) == rgb.len() {
        for (n, p) in rgb.iter().enumerate() {
            let (r, g, b) = (n / (size * size), n / size % size, n % size);
            data[r + g * size + b * size * size] = *p;
        }
    }
    finish(size, data, [0.0; 3], [1.0; 3])
}

fn finish(
    size: usize,
    data: Vec<[f32; 3]>,
    min: [f32; 3],
    max: [f32; 3],
) -> Result<Table3d, String> {
    if !(2..=256).contains(&size) || data.len() != size.pow(3) {
        return Err(format!(
            "expected {size}x{size}x{size} entries, found {}",
            data.len()
        ));
    }
    Ok(Table3d {
        size,
        data,
        min,
        max,
    })
}

impl Table3d {
    /// The colour the table gives `rgb`, with trilinear interpolation.
    pub fn sample(&self, rgb: [f32; 3]) -> [f32; 3] {
        let n = self.size;
        let pos: [f32; 3] = std::array::from_fn(|c| {
            let span = (self.max[c] - self.min[c]).max(1e-6);
            ((rgb[c] - self.min[c]) / span).clamp(0.0, 1.0) * (n - 1) as f32
        });
        let low: [usize; 3] = pos.map(|p| (p as usize).min(n - 2));
        let at = |r: usize, g: usize, b: usize| self.data[r + g * n + b * n * n];
        let t: [f32; 3] = std::array::from_fn(|c| pos[c] - low[c] as f32);
        let mut out = [0.0; 3];
        for corner in 0..8 {
            let (dr, dg, db) = (corner & 1, corner >> 1 & 1, corner >> 2 & 1);
            let weight = [dr, dg, db]
                .iter()
                .zip(t)
                .map(|(&d, t)| if d == 1 { t } else { 1.0 - t })
                .product::<f32>();
            let v = at(low[0] + dr, low[1] + dg, low[2] + db);
            out.iter_mut().zip(v).for_each(|(o, v)| *o += v * weight);
        }
        out
    }
}

#[cfg(test)]
#[path = "lookup_tests.rs"]
mod tests;
