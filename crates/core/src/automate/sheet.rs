//! Contact Sheet: many pictures small on one page, with their names.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::Fonts;
use super::step::lock;
use crate::doc::{Document, Layer, LayerKind, TextAlign, TextSpec};
use crate::geom::IRect;
use crate::io;
use crate::stacking::combine;
use crate::tile::Pixels;
use crate::transform::{Method, Turn, scale_image, turn_image};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sheet {
    /// The page in inches, and its pixels to the inch.
    pub width: f32,
    pub height: f32,
    pub dpi: f32,
    pub columns: u32,
    pub rows: u32,
    /// Across first, then down; or the other way.
    pub across: bool,
    /// The room between pictures in inches; by itself when `None`.
    pub gap: Option<f32>,
    /// Pictures are turned when they fill their place better that way.
    pub turn: bool,
    /// The size of the names in points; `None` for no names.
    pub names: Option<f32>,
    /// One layer in the end.
    pub flat: bool,
}

impl Default for Sheet {
    fn default() -> Self {
        Self {
            width: 8.0,
            height: 10.0,
            dpi: 300.0,
            columns: 5,
            rows: 6,
            across: true,
            gap: None,
            turn: false,
            names: Some(12.0),
            flat: true,
        }
    }
}

impl Sheet {
    pub fn on_a_page(&self) -> usize {
        (self.columns.max(1) * self.rows.max(1)) as usize
    }

    fn size(&self) -> (i32, i32) {
        let side = |v: f32| (v * self.dpi).round().clamp(16.0, 30000.0) as i32;
        (side(self.width), side(self.height))
    }

    /// Where the picture and the name in place `i` of a page go.
    fn place(&self, i: usize) -> (IRect, IRect) {
        let (w, h) = self.size();
        let (cols, rows) = (self.columns.max(1) as i32, self.rows.max(1) as i32);
        let (col, row) = if self.across {
            (i as i32 % cols, i as i32 / cols)
        } else {
            (i as i32 / rows, i as i32 % rows)
        };
        let gap = match self.gap {
            Some(inches) => (inches * self.dpi).round() as i32,
            None => w.min(h) / 40,
        };
        let gap = gap.clamp(0, w.min(h) / 4);
        let cell = ((w - gap * (cols + 1)) / cols, (h - gap * (rows + 1)) / rows);
        let cell = (cell.0.max(4), cell.1.max(4));
        let name = self.names.map_or(0, |points| {
            ((points / 72.0 * self.dpi * 1.5).ceil() as i32).min(cell.1 / 2)
        });
        let (x, y) = (gap + col * (cell.0 + gap), gap + row * (cell.1 + gap));
        (
            IRect::new(x, y, cell.0, cell.1 - name),
            IRect::new(x, y + cell.1 - name, cell.0, name),
        )
    }
}

/// The page with these files on it, and what could not be read. `page` counts
/// from 0. `None` when none of its files could be read.
pub fn contact_sheet(
    files: &[PathBuf],
    how: &Sheet,
    page: usize,
    fonts: &Fonts,
) -> (Option<Document>, Vec<String>) {
    let (w, h) = how.size();
    let mut out = Document::new(w as u32, h as u32, Some([255; 4]));
    out.info.dpi = how.dpi;
    let mut notes = Vec::new();
    let mut any = false;
    let some = files.iter().skip(page * how.on_a_page());
    for (i, path) in some.take(how.on_a_page()).enumerate() {
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let doc = match io::open(path) {
            Ok(loaded) => loaded.doc,
            Err(e) => {
                notes.push(format!("{name}: {e}"));
                continue;
            }
        };
        let (at, below) = how.place(i);
        any |= put(&mut out, doc, &name, at, how.turn, fonts);
        if let Some(points) = how.names {
            caption(&mut out, &name, below, points / 72.0 * how.dpi, fonts);
        }
    }
    if how.flat {
        out.flatten_image();
    }
    (any.then_some(out), notes)
}

/// A picture as a layer, as large as fits in `at`, in its middle.
fn put(
    out: &mut Document,
    doc: Document,
    name: &str,
    at: IRect,
    turn: bool,
    fonts: &Fonts,
) -> bool {
    // One plain layer in the colors of the page.
    let Some(mut doc) = combine(&[(name.to_owned(), doc)]) else {
        return false;
    };
    let mut library = lock(fonts);
    let lies = |w: u32, h: u32| w >= h;
    if turn && lies(doc.width, doc.height) != lies(at.w as u32, at.h as u32) {
        turn_image(&mut doc, Turn::Clockwise, &mut library);
    }
    let by = (f64::from(at.w) / f64::from(doc.width)).min(f64::from(at.h) / f64::from(doc.height));
    let by = by.min(1.0);
    let side = |v: u32| ((f64::from(v) * by).round() as u32).max(1);
    let size = (side(doc.width), side(doc.height));
    scale_image(&mut doc, size, Method::Automatic, false, &mut library);
    let rect = IRect::new(
        at.x + (at.w - size.0 as i32) / 2,
        at.y + (at.h - size.1 as i32) / 2,
        size.0 as i32,
        size.1 as i32,
    );
    let mut layer = Layer::raster(out.allocate_id(), name);
    layer.pixels = out.drawn_from(&doc, doc.canvas());
    layer.props.offset = (rect.x, rect.y);
    out.insert_top(layer);
    true
}

fn caption(out: &mut Document, name: &str, at: IRect, size: f32, fonts: &Fonts) {
    let mut library = lock(fonts);
    let mut spec = TextSpec {
        text: name.to_owned(),
        size: size.min(at.h as f32 / 1.2),
        align: TextAlign::Center,
        ..TextSpec::default()
    };
    // A name that is too long is cut in its middle.
    let wide = |spec: &TextSpec, library: &mut crate::text::FontLibrary| {
        library.render(spec).content_bounds().w
    };
    let letters: Vec<char> = name.chars().collect();
    let mut kept = letters.len();
    while wide(&spec, &mut library) > at.w && kept > 6 {
        kept -= (kept / 8).max(1);
        let (a, b) = (kept / 2, kept - kept / 2);
        let start: String = letters[..a].iter().collect();
        let end: String = letters[letters.len() - b..].iter().collect();
        spec.text = format!("{start}…{end}");
    }
    let x = f64::from(at.x) + f64::from(at.w) / 2.0;
    let y = f64::from(at.y) + f64::from(spec.size);
    spec.transform = [1.0, 0.0, 0.0, 1.0, x as _, y as _];
    library.fit(&mut spec);
    let mut layer = Layer::new(
        out.allocate_id(),
        name.to_owned(),
        LayerKind::Text(Box::new(spec.clone())),
    );
    layer.pixels = out.adopt(Pixels::U8(library.render(&spec)));
    drop(library);
    out.insert_top(layer);
}
